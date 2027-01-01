use std::ptr;

use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};

fn names_in(list: &[u16]) -> Vec<String> {
    list.split(|unit| *unit == 0)
        .filter(|name| !name.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

pub fn preferred_languages() -> Vec<String> {
    let (mut count, mut length) = (0, 0);
    // SAFETY: with no buffer and a length of zero, the call only writes the two numbers, both on this frame.
    let is_sized = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, ptr::null_mut(), &mut length)
    };
    if is_sized == 0 {
        return Vec::new();
    }
    let mut list = vec![0; length as usize];
    // SAFETY: `list` has the `length` units the call is told it may write.
    let is_read = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            list.as_mut_ptr(),
            &mut length,
        )
    };
    if is_read == 0 {
        return Vec::new();
    }
    names_in(&list)
}

#[cfg(test)]
mod tests {
    use super::{names_in, preferred_languages};

    #[test]
    fn the_list_ends_at_the_double_zero() {
        let list: Vec<u16> = "pt-BR\0en-US\0\0".encode_utf16().collect();
        assert_eq!(names_in(&list), ["pt-BR", "en-US"]);
        assert!(names_in(&[0]).is_empty());
    }

    #[test]
    fn this_windows_says_at_least_one() {
        let all = preferred_languages();
        assert!(all.iter().any(|name| name.len() >= 2), "{all:?}");
    }
}
