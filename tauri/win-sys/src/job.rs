use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;

use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_LIMIT_PROCESS_MEMORY,
    JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK, JOBOBJECT_BASIC_LIMIT_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};

pub struct Job(OwnedHandle);

impl Job {
    pub fn new() -> io::Result<Self> {
        Self::with_limits(
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK,
            0,
        )
    }

    pub fn with_memory(most: usize) -> io::Result<Self> {
        Self::with_limits(
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_PROCESS_MEMORY,
            most,
        )
    }

    fn with_limits(flags: JOB_OBJECT_LIMIT, memory: usize) -> io::Result<Self> {
        // SAFETY: null attributes and a null name ask for an unnamed job with the default security, so nothing is borrowed.
        let raw = unsafe { CreateJobObjectW(null(), null()) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is the job handle CreateJobObjectW just returned: valid, and owned by nobody else.
        let job = unsafe { OwnedHandle::from_raw_handle(raw) };
        let limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
            BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
                LimitFlags: flags,
                ..Default::default()
            },
            ProcessMemoryLimit: memory,
            ..Default::default()
        };
        let length = u32::try_from(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
            .map_err(io::Error::other)?;
        // SAFETY: `job` is alive, and `limits` is a JOBOBJECT_EXTENDED_LIMIT_INFORMATION of exactly `length` bytes that outlives the call.
        let ok = unsafe {
            SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                length,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(job))
    }

    pub fn assign(&self, process_id: u32) -> io::Result<()> {
        // SAFETY: OpenProcess takes no pointers; a process that is gone only makes it return null.
        let raw = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, process_id) };
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `raw` is the process handle OpenProcess just returned: valid, and owned by nobody else.
        let process = unsafe { OwnedHandle::from_raw_handle(raw) };
        // SAFETY: the job and the process handles are both alive for the call.
        let ok =
            unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.as_raw_handle()) };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::process::Stdio;
    use std::time::Duration;

    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::process::{Child, Command};
    use windows_sys::Win32::System::JobObjects::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

    use super::Job;

    const WAIT: Duration = Duration::from_secs(30);
    const SLEEPER: &str = "Start-Sleep -Seconds 300";
    const PARENT: &str = "$null = [Console]::In.ReadLine(); \
        $info = New-Object Diagnostics.ProcessStartInfo; \
        $info.FileName = 'ping.exe'; \
        $info.Arguments = '-n 300 127.0.0.1'; \
        $info.UseShellExecute = $false; \
        $info.CreateNoWindow = $true; \
        $info.RedirectStandardOutput = $true; \
        $child = [Diagnostics.Process]::Start($info); \
        [Console]::Out.WriteLine($child.Id); \
        Start-Sleep -Seconds 300";

    fn powershell(script: &str) -> Child {
        Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    }

    async fn is_running(process_id: u32) -> bool {
        let filter = format!("PID eq {process_id}");
        let listed = Command::new("tasklist")
            .args(["/FI", filter.as_str(), "/FO", "CSV", "/NH"])
            .output()
            .await
            .unwrap();
        String::from_utf8_lossy(&listed.stdout).contains(&format!("\"{process_id}\""))
    }

    async fn kill(process_id: u32) {
        Command::new("taskkill")
            .args(["/PID", process_id.to_string().as_str(), "/F"])
            .output()
            .await
            .unwrap();
    }

    async fn grandchild_of(parent: &mut Child) -> u32 {
        let mut stdin = parent.stdin.take().unwrap();
        stdin.write_all(b"go\r\n").await.unwrap();
        stdin.flush().await.unwrap();
        let mut line = String::new();
        let mut stdout = BufReader::new(parent.stdout.take().unwrap());
        tokio::time::timeout(WAIT, stdout.read_line(&mut line))
            .await
            .unwrap()
            .unwrap();
        line.trim().parse().unwrap()
    }

    #[tokio::test]
    async fn a_process_in_the_job_dies_when_the_job_closes() {
        let mut child = powershell(SLEEPER);
        let job = Job::new().unwrap();
        job.assign(child.id().unwrap()).unwrap();
        let early = tokio::time::timeout(Duration::from_secs(3), child.wait()).await;
        assert!(early.is_err(), "o processo saiu antes de o job fechar");

        drop(job);

        let closed = tokio::time::timeout(WAIT, child.wait()).await;
        assert!(
            closed.is_ok(),
            "o processo, que dormiria 300 s, continuou vivo depois de o job fechar"
        );
    }

    #[tokio::test]
    async fn a_process_in_the_job_gets_no_more_memory_than_its_limit() {
        const ASKS: &str = "$null = [Console]::In.ReadLine(); \
            try { $a = New-Object byte[] 1000000000; [Console]::Out.WriteLine('1') } \
            catch { [Console]::Out.WriteLine('0') }";
        for (most, got) in [(500_000_000, 0), (4_000_000_000, 1)] {
            let mut child = powershell(ASKS);
            let job = Job::with_memory(most).unwrap();
            job.assign(child.id().unwrap()).unwrap();
            assert_eq!(grandchild_of(&mut child).await, got);
        }
    }

    #[tokio::test]
    async fn what_a_process_in_the_job_starts_is_outside_the_job_and_outlives_it() {
        let mut parent = powershell(PARENT);
        let job = Job::new().unwrap();
        job.assign(parent.id().unwrap()).unwrap();
        let grandchild = grandchild_of(&mut parent).await;
        assert!(is_running(grandchild).await);

        drop(job);

        tokio::time::timeout(WAIT, parent.wait())
            .await
            .unwrap()
            .unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        let survived = is_running(grandchild).await;
        kill(grandchild).await;
        assert!(survived, "o que o processo do job subiu morreu com o job");
    }

    #[tokio::test]
    async fn without_the_breakaway_limit_the_same_grandchild_dies_with_the_job() {
        let mut parent = powershell(PARENT);
        let job = Job::with_limits(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, 0).unwrap();
        job.assign(parent.id().unwrap()).unwrap();
        let grandchild = grandchild_of(&mut parent).await;
        assert!(is_running(grandchild).await);

        drop(job);

        tokio::time::timeout(WAIT, parent.wait())
            .await
            .unwrap()
            .unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        let survived = is_running(grandchild).await;
        kill(grandchild).await;
        assert!(
            !survived,
            "o teste da regra não prova nada: o neto nunca esteve no job"
        );
    }
}
