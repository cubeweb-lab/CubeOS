// Хост-тесты движка регулярных выражений qlibc (regex.h).
// Редактировал: CubeDev

use qlibc::regex::{regcomp, regexec, regfree, RegexT, RegMatch};

fn cstr(bytes: &[u8]) -> Vec<u8> {
    let mut v = bytes.to_vec();
    v.push(0);
    v
}

fn compile(pattern: &[u8], flags: i32) -> RegexT {
    let mut re = RegexT { re_nsub: 0, opaque: core::ptr::null_mut() };
    let buf = cstr(pattern);
    let rc = unsafe { regcomp(&mut re, buf.as_ptr(), flags) };
    assert_eq!(rc, 0, "regcomp failed for {:?}", core::str::from_utf8(pattern));
    re
}

fn matches(re: &RegexT, text: &[u8]) -> Option<(i64, i64)> {
    let mut m = RegMatch { rm_so: -1, rm_eo: -1 };
    let buf = cstr(text);
    let rc = unsafe { regexec(re, buf.as_ptr(), 1, &mut m, 0) };
    if rc == 0 { Some((m.rm_so, m.rm_eo)) } else { None }
}

const REG_EXTENDED: i32 = 1;
const REG_ICASE: i32 = 2;
const REG_NEWLINE: i32 = 4;

#[test]
fn test_literals_and_anchors() {
    let mut re = compile(b"abc", REG_EXTENDED);
    assert_eq!(matches(&re, b"xxabcyy"), Some((2, 5)));
    assert_eq!(matches(&re, b"ab"), None);
    unsafe { regfree(&mut re); }

    let mut re = compile(b"^abc$", REG_EXTENDED);
    assert_eq!(matches(&re, b"abc"), Some((0, 3)));
    assert_eq!(matches(&re, b"xabc"), None);
    unsafe { regfree(&mut re); }
}

#[test]
fn test_quantifiers_and_alternation() {
    let mut re = compile(b"a+b*c?", REG_EXTENDED);
    assert_eq!(matches(&re, b"xxaaabbc"), Some((2, 8)));
    unsafe { regfree(&mut re); }

    let mut re = compile(b"cat|dog", REG_EXTENDED);
    assert_eq!(matches(&re, b"a dog here"), Some((2, 5)));
    unsafe { regfree(&mut re); }

    let mut re = compile(b"^a{2,3}$", REG_EXTENDED);
    assert_eq!(matches(&re, b"aa"), Some((0, 2)));
    assert_eq!(matches(&re, b"aaa"), Some((0, 3)));
    assert_eq!(matches(&re, b"a"), None);
    assert_eq!(matches(&re, b"aaaa"), None);
    unsafe { regfree(&mut re); }
}

#[test]
fn test_classes_and_dot() {
    let mut re = compile(b"[a-c]+[0-9]", REG_EXTENDED);
    assert_eq!(matches(&re, b"--abc7--"), Some((2, 6)));
    unsafe { regfree(&mut re); }

    let mut re = compile(b"a.c", REG_EXTENDED);
    assert_eq!(matches(&re, b"abc"), Some((0, 3)));
    assert_eq!(matches(&re, b"ac"), None);
    unsafe { regfree(&mut re); }

    let mut re = compile(b"[^0-9]+", REG_EXTENDED);
    assert_eq!(matches(&re, b"123abc456"), Some((3, 6)));
    unsafe { regfree(&mut re); }

    let mut re = compile(b"[[:digit:]]+", REG_EXTENDED);
    assert_eq!(matches(&re, b"ab123cd"), Some((2, 5)));
    unsafe { regfree(&mut re); }
}

#[test]
fn test_groups_and_captures() {
    let mut re = compile(b"(ab)+", REG_EXTENDED);
    let mut caps = [RegMatch { rm_so: -1, rm_eo: -1 }; 2];
    let buf = cstr(b"xxababyy");
    let rc = unsafe { regexec(&re, buf.as_ptr(), 2, caps.as_mut_ptr(), 0) };
    assert_eq!(rc, 0);
    assert_eq!((caps[0].rm_so, caps[0].rm_eo), (2, 6));
    assert_eq!((caps[1].rm_so, caps[1].rm_eo), (4, 6));
    unsafe { regfree(&mut re); }
}

#[test]
fn test_icase_and_escape() {
    let mut re = compile(b"hello", REG_EXTENDED | REG_ICASE);
    assert_eq!(matches(&re, b"HeLLo"), Some((0, 5)));
    unsafe { regfree(&mut re); }

    let mut re = compile(b"a\\.b", REG_EXTENDED);
    assert_eq!(matches(&re, b"a.b"), Some((0, 3)));
    assert_eq!(matches(&re, b"axb"), None);
    unsafe { regfree(&mut re); }
}

#[test]
fn test_newline_anchors() {
    let mut re = compile(b"^two$", REG_EXTENDED | REG_NEWLINE);
    assert_eq!(matches(&re, b"one\ntwo\nthree"), Some((4, 7)));
    unsafe { regfree(&mut re); }
}

#[test]
fn test_basic_regex() {
    // BRE: группы и альтернатива задаются через обратную косую черту.
    let mut re = compile(b"\\(ab\\)\\|cd", 0);
    assert_eq!(matches(&re, b"xxcdyy"), Some((2, 4)));
    assert_eq!(matches(&re, b"xxabyy"), Some((2, 4)));
    unsafe { regfree(&mut re); }
}
