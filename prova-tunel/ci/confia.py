import os
import pty
import re
import select
import struct
import fcntl
import sys
import termios
import time

pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"
    os.execvp("claude", ["claude", "--model", "haiku"])
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))
answers = [
    (r"trustthisfolder|Doyoutrust|trustthefiles", b"\x1b[B\r", "confiar na pasta"),
    (r"usethisAPIkey", b"\x1b[A\r", "usar a chave de mentira"),
    (r"Choosethetextstyle|textstylethatlooksbest", b"\r", "tema"),
    (r"PressEntertocontinue", b"\r", "continuar"),
    (r"\?forshortcuts|/helpforhelp|Try\"", None, "pronto"),
]
seen, done, start = "", set(), time.time()
while time.time() - start < 60:
    if select.select([fd], [], [], 1)[0]:
        try:
            seen += os.read(fd, 65536).decode(errors="replace")
        except OSError:
            break
        continue
    flat = re.sub(r"\s+", "", re.sub(r"\x1b\[[0-9;?<>=]*[a-zA-Z]|\x1b[()][A-Z0-9]|\x1b\][^\x07]*\x07", "", seen))
    for pattern, keys, name in answers:
        if re.search(pattern, flat):
            print(f"tela: {name}: ...{flat[-700:]}")
            done.add(name)
            seen = ""
            for key in re.findall(rb"\x1b\[.|.", keys or b"", re.S):
                os.write(fd, key)
                time.sleep(0.4)
            break
    else:
        if flat:
            print("tela sem resposta:", flat[-400:])
            seen = ""
    if "pronto" in done:
        break
os.write(fd, b"\x03")
time.sleep(0.5)
os.write(fd, b"\x03")
time.sleep(2)
try:
    os.kill(pid, 15)
except ProcessLookupError:
    pass
sys.exit(0 if "confiar na pasta" in done else 1)
