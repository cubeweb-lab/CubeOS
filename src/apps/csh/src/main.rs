#![no_std]
#![no_main]
#![allow(static_mut_refs)]

extern crate alloc;

// csh: командная оболочка CubeOS. Работает только через cube_syscall и qlibc.
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicU32, Ordering};
use cube_syscall as sys;

struct QlibcAlloc;

unsafe impl GlobalAlloc for QlibcAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() <= 16 {
            qlibc::stdlib::malloc(layout.size())
        } else {
            let mut ptr: *mut u8 = core::ptr::null_mut();
            if qlibc::stdlib::posix_memalign(&mut ptr, layout.align(), layout.size()) == 0 {
                ptr
            } else {
                core::ptr::null_mut()
            }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        qlibc::stdlib::free(ptr);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() <= 16 {
            qlibc::stdlib::realloc(ptr, new_size)
        } else {
            let new_ptr = self.alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !new_ptr.is_null() {
                core::ptr::copy_nonoverlapping(ptr, new_ptr, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
            new_ptr
        }
    }
}

#[global_allocator]
static ALLOC: QlibcAlloc = QlibcAlloc;

const MAX_LINE: usize = 1024;
const MAX_HISTORY: usize = 32;
const MAX_SOURCE_DEPTH: usize = 8;
static TEMP_SEQ: AtomicU32 = AtomicU32::new(1);

const O_RDONLY: usize = 0;
const O_WRONLY: usize = 1;
const O_CREAT: usize = 0o100;
const O_TRUNC: usize = 0o1000;
const O_APPEND: usize = 0o2000;
const S_IFMT: u32 = 0o170000;
const S_IFCHR: u32 = 0o020000;
const S_IFDIR: u32 = 0o040000;

fn error_text(code: i32) -> &'static str {
    match code.abs() {
        0 => "Success",
        1 => "Operation not permitted",
        2 => "No such file or directory",
        3 => "No such process",
        4 => "Interrupted system call",
        5 => "Input/output error",
        6 => "No such device or address",
        7 => "Argument list too long",
        8 => "Exec format error",
        9 => "Bad file descriptor",
        10 => "No child processes",
        11 => "Resource temporarily unavailable",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        14 => "Bad address",
        16 => "Device or resource busy",
        17 => "File exists",
        19 => "No such device",
        20 => "Not a directory",
        21 => "Is a directory",
        22 => "Invalid argument",
        24 => "Too many open files",
        28 => "No space left on device",
        32 => "Broken pipe",
        38 => "Function is not implemented",
        _ => "Unknown error",
    }
}

fn syscall_errno(ret: isize) -> i32 {
    if ret < 0 {
        let code = -ret;
        if code > 0 && code < 256 { code as i32 } else { 5 }
    } else {
        0
    }
}

fn is_tty(fd: usize) -> bool {
    let mut st = sys::KernelStat::default();
    if sys::fstat(fd, &mut st) == 0 {
        (st.st_mode & S_IFMT) == S_IFCHR
    } else {
        fd <= 2
    }
}

fn write_all(fd: usize, buf: &[u8]) -> bool {
    let mut written = 0usize;
    while written < buf.len() {
        let n = sys::write(fd, &buf[written..]);
        if n <= 0 {
            return false;
        }
        written += n as usize;
    }
    true
}

fn emit_fd(fd: usize, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    if !is_tty(fd) {
        write_all(fd, bytes);
        return;
    }
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            write_all(fd, &bytes[start..i]);
            write_all(fd, b"\r\n");
            start = i + 1;
        }
    }
    if start < bytes.len() {
        write_all(fd, &bytes[start..]);
    }
}

fn out(s: &str) {
    emit_fd(sys::STDOUT, s.as_bytes());
}

fn err(s: &str) {
    emit_fd(sys::STDERR, s.as_bytes());
}

fn perror_cmd(cmd: &str, target: Option<&str>, code: i32) {
    let mut msg = String::from("csh: ");
    msg.push_str(cmd);
    if let Some(t) = target {
        if t != cmd && !t.is_empty() {
            msg.push_str(": ");
            msg.push_str(t);
        }
    }
    msg.push_str(": ");
    msg.push_str(error_text(code));
    msg.push('\n');
    err(&msg);
}

fn print_i64(mut val: i64) {
    if val < 0 {
        out("-");
        val = val.wrapping_neg();
    }
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    if val == 0 {
        idx -= 1;
        buf[idx] = b'0';
    } else {
        while val > 0 && idx > 0 {
            idx -= 1;
            buf[idx] = b'0' + (val % 10) as u8;
            val /= 10;
        }
    }
    out(core::str::from_utf8(&buf[idx..]).unwrap_or("?"));
}

fn print_f64(val: f64) {
    if val.is_nan() {
        out("NaN");
        return;
    }
    let scaled = qlibc::libm::round(val * 10000.0) as i64;
    let abs_scaled = if scaled < 0 {
        out("-");
        scaled.wrapping_neg()
    } else {
        scaled
    };
    print_i64(abs_scaled / 10000);
    out(".");
    let frac = [
        b'0' + ((abs_scaled / 1000) % 10) as u8,
        b'0' + ((abs_scaled / 100) % 10) as u8,
        b'0' + ((abs_scaled / 10) % 10) as u8,
        b'0' + (abs_scaled % 10) as u8,
    ];
    out(core::str::from_utf8(&frac).unwrap_or("0000"));
}

fn temp_path(tag: &str) -> String {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = sys::getpid();
    format!("/tmp/.csh_{}_{}_{}", tag, pid, seq)
}

fn read_file_string(path: &str) -> Result<String, i32> {
    let fd = sys::open(path.as_bytes(), O_RDONLY);
    if fd < 0 {
        return Err(syscall_errno(fd));
    }
    let mut data: Vec<u8> = Vec::new();
    let mut buf = [0u8; 512];
    loop {
        let n = sys::read(fd as usize, &mut buf);
        if n < 0 {
            let e = syscall_errno(n);
            sys::close(fd as usize);
            return Err(e);
        }
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n as usize]);
        if data.len() > 65536 {
            break;
        }
    }
    sys::close(fd as usize);
    Ok(String::from_utf8_lossy(&data).into_owned())
}

#[derive(Clone)]
struct Var {
    name: String,
    value: String,
    exported: bool,
}

#[derive(Clone)]
struct Job {
    pid: i64,
    cmd: String,
    done: Option<i32>,
}

struct Shell {
    vars: Vec<Var>,
    last_status: i32,
    history: Vec<String>,
    jobs: Vec<Job>,
    exit_requested: Option<i32>,
    source_depth: usize,
    sub_depth: usize,
}

impl Shell {
    fn new() -> Self {
        let mut sh = Self {
            vars: Vec::new(),
            last_status: 0,
            history: Vec::new(),
            jobs: Vec::new(),
            exit_requested: None,
            source_depth: 0,
            sub_depth: 0,
        };
        sh.set_var("BIN_PATH", "/bin");
        sh.set_var("PATH", "/bin");
        sh.set_var("HOME", "/");
        sh.set_var("USER", "root");
        sh.set_var("HOSTNAME", "cubeos");
        sh.set_var("SHELL", "/bin/csh");
        sh.set_var("PWD", "/");
        sh.set_var("OLDPWD", "/");
        sh.set_var("IFS", " \t\n");
        sh.set_var("PS1", "\x1b[1;32m$USER@$HOSTNAME\x1b[0m:\x1b[1;34m$PWD\x1b[0m# ");
        sh.set_exported("BIN_PATH", true);
        sh.set_exported("PATH", true);
        sh.set_exported("HOME", true);
        sh.set_exported("USER", true);
        sh.set_exported("SHELL", true);
        sh
    }

    fn get_var(&self, name: &str) -> Option<&str> {
        self.vars.iter().find(|v| v.name == name).map(|v| v.value.as_str())
    }

    fn set_var(&mut self, name: &str, value: &str) {
        if let Some(v) = self.vars.iter_mut().find(|v| v.name == name) {
            v.value.clear();
            v.value.push_str(value);
        } else {
            self.vars.push(Var {
                name: name.to_string(),
                value: value.to_string(),
                exported: false,
            });
        }
    }

    fn set_exported(&mut self, name: &str, value: bool) {
        if let Some(v) = self.vars.iter_mut().find(|v| v.name == name) {
            v.exported = value;
        }
    }

    fn unset_var(&mut self, name: &str) {
        self.vars.retain(|v| v.name != name);
    }
}

#[derive(Copy, Clone, PartialEq)]
enum RedirKind {
    In,
    Out,
    Append,
    ErrOut,
    ErrAppend,
    ErrToOut,
    AllOut,
    AllAppend,
}

#[derive(Clone)]
struct Redir {
    kind: RedirKind,
    target: String,
}

#[derive(Clone)]
struct Command {
    words: Vec<String>,
    redirs: Vec<Redir>,
}

struct Pipeline {
    commands: Vec<Command>,
    background: bool,
}

#[derive(Copy, Clone, PartialEq)]
enum Conn {
    Always,
    And,
    Or,
}

struct ListEntry {
    conn: Conn,
    pipeline: Pipeline,
}

#[derive(Clone)]
enum Tok {
    Word(String),
    Pipe,
    Semi,
    AndIf,
    OrIf,
    Amp,
    Redir(RedirKind),
}

fn skip_single(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'\'' {
            return i + 1;
        }
        i += 1;
    }
    i
}

fn skip_double(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
        } else if bytes[i] == b'"' {
            return i + 1;
        } else {
            i += 1;
        }
    }
    i
}

fn skip_paren(bytes: &[u8], mut i: usize) -> usize {
    // i указывает на символ после "$("
    let mut depth = 1usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => i = skip_single(bytes, i),
            b'"' => i = skip_double(bytes, i),
            b'\\' if i + 1 < bytes.len() => i += 2,
            b'(' => { depth += 1; i += 1; }
            b')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => i += 1,
        }
    }
    i
}

fn tokenize(line: &str) -> Result<Vec<Tok>, String> {
    let bytes = line.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b' ' || c == b'\t' || c == b'\r' {
            i += 1;
            continue;
        }
        if c == b'#' {
            break;
        }
        if c == b'\n' {
            i += 1;
            continue;
        }
        if c == b';' {
            toks.push(Tok::Semi);
            i += 1;
            continue;
        }
        if c == b'|' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'|' {
                toks.push(Tok::OrIf);
                i += 2;
            } else {
                toks.push(Tok::Pipe);
                i += 1;
            }
            continue;
        }
        if c == b'&' {
            if i + 2 < bytes.len() && &bytes[i..i + 3] == b"&>>" {
                toks.push(Tok::Redir(RedirKind::AllAppend));
                i += 3;
            } else if i + 1 < bytes.len() && bytes[i + 1] == b'&' {
                toks.push(Tok::AndIf);
                i += 2;
            } else if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                toks.push(Tok::Redir(RedirKind::AllOut));
                i += 2;
            } else {
                toks.push(Tok::Amp);
                i += 1;
            }
            continue;
        }
        if c == b'<' {
            toks.push(Tok::Redir(RedirKind::In));
            i += 1;
            continue;
        }
        if c == b'>' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                toks.push(Tok::Redir(RedirKind::Append));
                i += 2;
            } else {
                toks.push(Tok::Redir(RedirKind::Out));
                i += 1;
            }
            continue;
        }
        if (c == b'1' || c == b'2') && i + 1 < bytes.len() && bytes[i + 1] == b'>' {
            if c == b'2' && i + 3 < bytes.len() && bytes[i + 2] == b'&' && bytes[i + 3] == b'1' {
                toks.push(Tok::Redir(RedirKind::ErrToOut));
                i += 4;
                continue;
            }
            if c == b'2' {
                if i + 2 < bytes.len() && bytes[i + 2] == b'>' {
                    toks.push(Tok::Redir(RedirKind::ErrAppend));
                    i += 3;
                } else {
                    toks.push(Tok::Redir(RedirKind::ErrOut));
                    i += 2;
                }
                continue;
            }
            if i + 2 < bytes.len() && bytes[i + 2] == b'>' {
                toks.push(Tok::Redir(RedirKind::Append));
                i += 3;
            } else {
                toks.push(Tok::Redir(RedirKind::Out));
                i += 2;
            }
            continue;
        }

        let start = i;
        while i < bytes.len() {
            let ch = bytes[i];
            if ch == b' ' || ch == b'\t' || ch == b'\r' || ch == b'\n' || ch == b';' || ch == b'|' || ch == b'&' || ch == b'<' || ch == b'>' {
                break;
            }
            if ch == b'\'' {
                i = skip_single(bytes, i);
            } else if ch == b'"' {
                i = skip_double(bytes, i);
            } else if ch == b'\\' {
                i = if i + 1 < bytes.len() { i + 2 } else { i + 1 };
            } else if ch == b'$' && i + 1 < bytes.len() && bytes[i + 1] == b'(' {
                i = skip_paren(bytes, i + 2);
            } else {
                i += 1;
            }
        }
        if i == start {
            return Err(format!("syntax error near '{}'", c as char));
        }
        toks.push(Tok::Word(String::from_utf8_lossy(&bytes[start..i]).into_owned()));
    }
    Ok(toks)
}

fn parse_line(line: &str) -> Result<Vec<ListEntry>, String> {
    let toks = tokenize(line)?;
    let mut entries: Vec<ListEntry> = Vec::new();
    let mut commands: Vec<Command> = Vec::new();
    let mut cur = Command { words: Vec::new(), redirs: Vec::new() };
    let mut conn = Conn::Always;
    let mut background = false;
    let mut i = 0usize;
    let mut saw_any = false;

    while i < toks.len() {
        match &toks[i] {
            Tok::Word(w) => {
                cur.words.push(w.clone());
                saw_any = true;
            }
            Tok::Redir(kind) => {
                i += 1;
                match toks.get(i) {
                    Some(Tok::Word(w)) => cur.redirs.push(Redir { kind: *kind, target: w.clone() }),
                    _ => return Err("syntax error: expected file name after redirection".to_string()),
                }
            }
            Tok::Pipe => {
                if cur.words.is_empty() && cur.redirs.is_empty() {
                    return Err("syntax error near '|'".to_string());
                }
                commands.push(core::mem::replace(&mut cur, Command { words: Vec::new(), redirs: Vec::new() }));
            }
            Tok::Semi | Tok::AndIf | Tok::OrIf | Tok::Amp => {
                if cur.words.is_empty() && cur.redirs.is_empty() {
                    if matches!(toks[i], Tok::Semi | Tok::Amp) && (commands.is_empty() || saw_any) {
                        // пустой элемент между ';' просто пропускаем
                    } else if !commands.is_empty() || !entries.is_empty() {
                        return Err("syntax error near connector".to_string());
                    }
                } else {
                    commands.push(core::mem::replace(&mut cur, Command { words: Vec::new(), redirs: Vec::new() }));
                }
                if !commands.is_empty() {
                    background = matches!(toks[i], Tok::Amp);
                    entries.push(ListEntry {
                        conn,
                        pipeline: Pipeline {
                            commands: core::mem::take(&mut commands),
                            background,
                        },
                    });
                    conn = match toks[i] {
                        Tok::AndIf => Conn::And,
                        Tok::OrIf => Conn::Or,
                        _ => Conn::Always,
                    };
                    background = false;
                    saw_any = false;
                }
            }
        }
        i += 1;
    }
    if !cur.words.is_empty() || !cur.redirs.is_empty() {
        commands.push(cur);
    }
    if !commands.is_empty() {
        entries.push(ListEntry {
            conn,
            pipeline: Pipeline { commands, background },
        });
    } else if saw_any {
        return Err("syntax error: unfinished pipeline".to_string());
    }
    Ok(entries)
}

fn var_name_char(c: u8, first: bool) -> bool {
    if first {
        c == b'_' || c.is_ascii_alphabetic()
    } else {
        c == b'_' || c.is_ascii_alphanumeric()
    }
}

fn append_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(bytes);
}

fn expand_dollar(shell: &mut Shell, raw: &[u8], i: usize, out: &mut Vec<u8>) -> usize {
    let mut pos = i + 1;
    if pos >= raw.len() {
        out.push(b'$');
        return pos;
    }
    match raw[pos] {
        b'?' => {
            append_bytes(out, shell.last_status.to_string().as_bytes());
            return pos + 1;
        }
        b'$' => {
            append_bytes(out, sys::getpid().to_string().as_bytes());
            return pos + 1;
        }
        b'#' => {
            append_bytes(out, b"0");
            return pos + 1;
        }
        b'0' => {
            append_bytes(out, b"/bin/csh");
            return pos + 1;
        }
        b'(' => {
            let end = skip_paren(raw, pos + 2);
            if end == raw.len() && (raw.is_empty() || raw[end - 1] != b')') {
                out.push(b'$');
                return pos;
            }
            let inner_end = if end > 0 { end - 1 } else { end };
            let script = String::from_utf8_lossy(&raw[pos + 1..inner_end]).into_owned();
            let result = command_substitute(shell, &script);
            append_bytes(out, result.as_bytes());
            return end;
        }
        b'{' => {
            let mut close = pos + 1;
            while close < raw.len() && raw[close] != b'}' {
                close += 1;
            }
            if close >= raw.len() {
                out.push(b'$');
                return pos;
            }
            let inside = String::from_utf8_lossy(&raw[pos + 1..close]).into_owned();
            let mut name = inside.as_str();
            let mut default: Option<&str> = None;
            if let Some(p) = inside.find(":-") {
                name = &inside[..p];
                default = Some(&inside[p + 2..]);
            } else if let Some(p) = inside.find('-') {
                name = &inside[..p];
                default = Some(&inside[p + 1..]);
            }
            let value = if name == "?" {
                Some(shell.last_status.to_string())
            } else {
                shell.get_var(name).map(|s| s.to_string())
            };
            match value {
                Some(v) if !v.is_empty() => append_bytes(out, v.as_bytes()),
                _ => {
                    if let Some(def) = default {
                        let expanded = expand_word_simple(shell, def.as_bytes());
                        append_bytes(out, expanded.as_bytes());
                    } else if inside.starts_with('#') {
                        let key = &inside[1..];
                        let len = shell.get_var(key).map(|v| v.len()).unwrap_or(0);
                        append_bytes(out, len.to_string().as_bytes());
                    }
                }
            }
            return close + 1;
        }
        _ => {}
    }
    if var_name_char(raw[pos], true) {
        let start = pos;
        pos += 1;
        while pos < raw.len() && var_name_char(raw[pos], false) {
            pos += 1;
        }
        let name = String::from_utf8_lossy(&raw[start..pos]).into_owned();
        if let Some(v) = shell.get_var(&name) {
            append_bytes(out, v.as_bytes());
        }
        return pos;
    }
    out.push(b'$');
    pos
}

fn expand_word_simple(shell: &mut Shell, raw: &[u8]) -> String {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < raw.len() {
        match raw[i] {
            b'$' => i = expand_dollar(shell, raw, i, &mut out),
            b'\\' if i + 1 < raw.len() => {
                out.push(raw[i + 1]);
                i += 2;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn expand_word(shell: &mut Shell, raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0usize;
    if !bytes.is_empty() && bytes[0] == b'~' && (bytes.len() == 1 || bytes[1] == b'/') {
        if let Some(home) = shell.get_var("HOME") {
            append_bytes(&mut out, home.as_bytes());
        }
        i = 1;
    }
    while i < bytes.len() {
        match bytes[i] {
            b'\'' => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\'' {
                        i += 1;
                        break;
                    }
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b'"' => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'"' {
                        i += 1;
                        break;
                    }
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        let n = bytes[i + 1];
                        if n == b'$' || n == b'"' || n == b'\\' || n == b'`' || n == b'\n' {
                            out.push(n);
                            i += 2;
                        } else {
                            out.push(b'\\');
                            i += 1;
                        }
                    } else if bytes[i] == b'$' {
                        i = expand_dollar(shell, bytes, i, &mut out);
                    } else {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'\\' => {
                if i + 1 < bytes.len() {
                    out.push(bytes[i + 1]);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            b'$' => {
                i = expand_dollar(shell, bytes, i, &mut out);
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn expand_words(shell: &mut Shell, words: &[String]) -> Vec<String> {
    words.iter().map(|w| expand_word(shell, w)).collect()
}

fn command_substitute(shell: &mut Shell, script: &str) -> String {
    if shell.sub_depth >= 8 {
        return String::new();
    }
    let path = temp_path("sub");
    let fd = sys::open(path.as_bytes(), O_WRONLY | O_CREAT | O_TRUNC);
    if fd < 0 {
        return String::new();
    }
    let saved = sys::dup(sys::STDOUT);
    if saved < 0 {
        sys::close(fd as usize);
        let _ = sys::unlink(path.as_bytes());
        return String::new();
    }
    sys::dup2(fd as usize, sys::STDOUT);
    sys::close(fd as usize);
    shell.sub_depth += 1;
    let saved_exit = shell.exit_requested.take();
    let saved_status = shell.last_status;
    let _ = execute_text(shell, script);
    shell.last_status = saved_status;
    shell.exit_requested = saved_exit;
    shell.sub_depth -= 1;
    sys::dup2(saved as usize, sys::STDOUT);
    sys::close(saved as usize);
    let data = read_file_string(&path).unwrap_or_default();
    let _ = sys::unlink(path.as_bytes());
    let trimmed = data.trim_end_matches('\n').trim_end_matches('\r');
    trimmed.to_string()
}

struct FdGuard {
    saved: [i32; 3],
}

impl FdGuard {
    fn save() -> Self {
        let mut saved = [-1i32; 3];
        for i in 0..3 {
            let d = sys::dup(i);
            saved[i] = d as i32;
        }
        Self { saved }
    }

    fn restore(self) {
        for i in 0..3 {
            if self.saved[i] >= 3 {
                sys::dup2(self.saved[i] as usize, i);
                sys::close(self.saved[i] as usize);
            }
        }
    }
}

fn open_for_redir(target: &str, kind: RedirKind) -> isize {
    let flags = match kind {
        RedirKind::Out | RedirKind::ErrOut | RedirKind::AllOut => O_WRONLY | O_CREAT | O_TRUNC,
        RedirKind::Append | RedirKind::ErrAppend | RedirKind::AllAppend => O_WRONLY | O_CREAT | O_APPEND,
        _ => O_RDONLY,
    };
    sys::open(target.as_bytes(), flags)
}

fn apply_redirs(redirs: &[Redir]) -> Result<(), String> {
    for r in redirs {
        match r.kind {
            RedirKind::ErrToOut => {
                if sys::dup2(sys::STDOUT, sys::STDERR) < 0 {
                    return Err(format!("csh: dup2: {}", error_text(5)));
                }
            }
            _ => {
                let fd = open_for_redir(&r.target, r.kind);
                if fd < 0 {
                    let code = syscall_errno(fd);
                    return Err(format!("csh: {}: {}", r.target, error_text(code)));
                }
                let target_fd = match r.kind {
                    RedirKind::In => 0,
                    RedirKind::Out | RedirKind::Append | RedirKind::AllOut | RedirKind::AllAppend => 1,
                    RedirKind::ErrOut | RedirKind::ErrAppend => 2,
                    RedirKind::ErrToOut => unreachable!(),
                };
                if sys::dup2(fd as usize, target_fd) < 0 {
                    let e = format!("csh: dup2: {}", error_text(5));
                    sys::close(fd as usize);
                    return Err(e);
                }
                if r.kind == RedirKind::AllOut || r.kind == RedirKind::AllAppend {
                    let _ = sys::dup2(target_fd, 2);
                }
                if fd as usize != target_fd {
                    sys::close(fd as usize);
                }
            }
        }
    }
    Ok(())
}

fn is_assignment(word: &str) -> bool {
    let bytes = word.as_bytes();
    if bytes.is_empty() || !var_name_char(bytes[0], true) {
        return false;
    }
    let mut i = 1usize;
    while i < bytes.len() && var_name_char(bytes[i], false) {
        i += 1;
    }
    i < bytes.len() && bytes[i] == b'='
}

fn split_assignment(word: &str) -> (&str, &str) {
    let pos = word.find('=').unwrap_or(word.len());
    (&word[..pos], if pos < word.len() { &word[pos + 1..] } else { "" })
}

fn escape_bytes(text: &str, out: &mut Vec<u8>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            out.push(b'\\');
            break;
        }
        match bytes[i] {
            b'n' => { out.push(b'\n'); i += 1; }
            b'r' => { out.push(b'\r'); i += 1; }
            b't' => { out.push(b'\t'); i += 1; }
            b'a' => { out.push(0x07); i += 1; }
            b'b' => { out.push(0x08); i += 1; }
            b'f' => { out.push(0x0c); i += 1; }
            b'v' => { out.push(0x0b); i += 1; }
            b'e' | b'E' => { out.push(0x1b); i += 1; }
            b'\\' => { out.push(b'\\'); i += 1; }
            b'x' => {
                i += 1;
                let mut val = 0u8;
                let mut digits = 0;
                while i < bytes.len() && digits < 2 {
                    let d = match bytes[i] {
                        b'0'..=b'9' => bytes[i] - b'0',
                        b'a'..=b'f' => bytes[i] - b'a' + 10,
                        b'A'..=b'F' => bytes[i] - b'A' + 10,
                        _ => break,
                    };
                    val = val.wrapping_mul(16).wrapping_add(d);
                    digits += 1;
                    i += 1;
                }
                out.push(val);
            }
            b'0'..=b'7' => {
                let mut val = 0u8;
                let mut digits = 0;
                while i < bytes.len() && digits < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                    val = val.wrapping_mul(8).wrapping_add(bytes[i] - b'0');
                    digits += 1;
                    i += 1;
                }
                out.push(val);
            }
            b'c' => {
                if i + 1 < bytes.len() {
                    out.push(bytes[i + 1]);
                }
                break;
            }
            other => { out.push(other); i += 1; }
        }
    }
}

fn builtin_echo(args: &[String]) -> i32 {
    let mut newline = true;
    let mut escapes = false;
    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "-n" => { newline = false; idx += 1; }
            "-e" => { escapes = true; idx += 1; }
            "-E" => { escapes = false; idx += 1; }
            "--" => { idx += 1; break; }
            _ => break,
        }
    }
    let mut buf = Vec::new();
    for (n, arg) in args[idx..].iter().enumerate() {
        if n > 0 {
            buf.push(b' ');
        }
        if escapes {
            escape_bytes(arg, &mut buf);
        } else {
            buf.extend_from_slice(arg.as_bytes());
        }
    }
    if newline {
        buf.push(b'\n');
    }
    emit_fd(sys::STDOUT, &buf);
    0
}

fn print_escaped_format(format_str: &str, args: &[String]) {
    let bytes = format_str.as_bytes();
    let mut outbuf = Vec::new();
    let mut arg_idx = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let start = i;
            i += 1;
            if i >= bytes.len() {
                outbuf.push(b'\\');
                break;
            }
            match bytes[i] {
                b'n' => { outbuf.push(b'\n'); i += 1; }
                b'r' => { outbuf.push(b'\r'); i += 1; }
                b't' => { outbuf.push(b'\t'); i += 1; }
                b'e' | b'E' => { outbuf.push(0x1b); i += 1; }
                b'\\' => { outbuf.push(b'\\'); i += 1; }
                b'x' => {
                    i += 1;
                    let mut val = 0u8;
                    let mut digits = 0;
                    while i < bytes.len() && digits < 2 {
                        let d = match bytes[i] {
                            b'0'..=b'9' => bytes[i] - b'0',
                            b'a'..=b'f' => bytes[i] - b'a' + 10,
                            b'A'..=b'F' => bytes[i] - b'A' + 10,
                            _ => break,
                        };
                        val = val.wrapping_mul(16).wrapping_add(d);
                        digits += 1;
                        i += 1;
                    }
                    outbuf.push(val);
                }
                b'0' => {
                    i += 1;
                    let mut val = 0u8;
                    let mut digits = 0;
                    while i < bytes.len() && digits < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                        val = val.wrapping_mul(8).wrapping_add(bytes[i] - b'0');
                        digits += 1;
                        i += 1;
                    }
                    outbuf.push(val);
                }
                _ => {
                    outbuf.extend_from_slice(&bytes[start..i]);
                    i += 1;
                }
            }
            continue;
        }
        if bytes[i] != b'%' {
            outbuf.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            outbuf.push(b'%');
            break;
        }
        if bytes[i] == b'%' {
            outbuf.push(b'%');
            i += 1;
            continue;
        }
        while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b'0' | b' ' | b'#' | b'.' | b'0'..=b'9' | b'l' | b'h') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let spec = bytes[i];
        i += 1;
        let arg = args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
        if spec != b'%' {
            arg_idx += 1;
        }
        match spec {
            b's' => outbuf.extend_from_slice(arg.as_bytes()),
            b'c' => {
                if let Some(c) = arg.as_bytes().first() {
                    outbuf.push(*c);
                }
            }
            b'd' | b'i' => {
                let n = arg.parse::<i64>().unwrap_or(0);
                outbuf.extend_from_slice(n.to_string().as_bytes());
            }
            b'u' => {
                let n = arg.parse::<u64>().unwrap_or(0);
                outbuf.extend_from_slice(n.to_string().as_bytes());
            }
            b'x' => {
                let n = u64::from_str_radix(arg, 16).unwrap_or(0);
                outbuf.extend_from_slice(format!("{:x}", n).as_bytes());
            }
            b'X' => {
                let n = u64::from_str_radix(arg, 16).unwrap_or(0);
                outbuf.extend_from_slice(format!("{:X}", n).as_bytes());
            }
            b'o' => {
                let n = u64::from_str_radix(arg, 8).unwrap_or(0);
                outbuf.extend_from_slice(format!("{:o}", n).as_bytes());
            }
            other => {
                outbuf.push(other);
            }
        }
    }
    emit_fd(sys::STDOUT, &outbuf);
}

fn resolve_binary(shell: &Shell, name: &str) -> Result<String, i32> {
    if name.contains('/') {
        let mut st = sys::KernelStat::default();
        let ret = sys::stat(name.as_bytes(), &mut st);
        if ret < 0 {
            return Err(syscall_errno(ret) as i32);
        }
        if (st.st_mode & S_IFMT) == S_IFDIR {
            return Err(21);
        }
        return Ok(name.to_string());
    }
    let bin_path = shell.get_var("BIN_PATH").unwrap_or("/bin");
    for dir in bin_path.split(':') {
        let base = if dir.is_empty() { "." } else { dir };
        let mut candidate = String::new();
        if base.ends_with('/') {
            candidate.push_str(base);
            candidate.push_str(name);
        } else {
            candidate.push_str(base);
            candidate.push('/');
            candidate.push_str(name);
        }
        let mut st = sys::KernelStat::default();
        if sys::stat(candidate.as_bytes(), &mut st) == 0 && (st.st_mode & S_IFMT) != S_IFDIR {
            return Ok(candidate);
        }
    }
    Err(2)
}

fn wait_for_pid(pid: i64) -> i32 {
    loop {
        let mut status = 0i32;
        let ret = sys::waitpid(pid as isize, Some(&mut status), 0);
        if ret < 0 {
            if ret == -4 {
                continue;
            }
            return 1;
        }
        if ret == pid as isize {
            return (status >> 8) & 0xFF;
        }
    }
}

fn spawn_external(shell: &Shell, words: &[String]) -> Result<i64, (i32, String)> {
    if words.is_empty() {
        return Err((2, "empty command".to_string()));
    }
    let path = resolve_binary(shell, &words[0]).map_err(|e| (e, words[0].clone()))?;
    let mut packed: Vec<&[u8]> = Vec::new();
    packed.push(path.as_bytes());
    for w in words {
        packed.push(w.as_bytes());
    }
    let pid = sys::exec(&packed);
    if pid < 0 {
        let code = if pid == -1 { 1 } else { syscall_errno(pid) };
        return Err((code, path));
    }
    Ok(pid as i64)
}

fn builtin_kind(name: &str) -> bool {
    matches!(
        name,
        ":" | "true" | "false" | "cd" | "pwd" | "echo" | "printf" | "export" | "unset"
            | "set" | "env" | "source" | "." | "exit" | "help" | "version" | "v" | "ls"
            | "cat" | "touch" | "mkdir" | "rm" | "cp" | "mv" | "sqrt" | "cubefetch"
            | "clear" | "jobs" | "wait" | "history" | "sleep" | "which"
    )
}

fn cmd_pwd() -> i32 {
    let mut cwd = [0u8; 256];
    let n = sys::getcwd(&mut cwd);
    if n > 0 {
        let s = core::str::from_utf8(&cwd[..n as usize]).unwrap_or("");
        out(s);
        out("\n");
        0
    } else {
        perror_cmd("pwd", None, syscall_errno(n));
        1
    }
}

fn cmd_ls(path: &str, long: bool) -> i32 {
    let fd = sys::open(path.as_bytes(), O_RDONLY | sys::O_DIRECTORY);
    if fd < 0 {
        let code = syscall_errno(fd);
        perror_cmd("ls", Some(path), if code == 0 { 20 } else { code });
        return 2;
    }
    let mut buf = [0u8; 2048];
    loop {
        let n = sys::getdents(fd as usize, &mut buf);
        if n < 0 {
            perror_cmd("ls", Some(path), syscall_errno(n));
            sys::close(fd as usize);
            return 2;
        }
        if n == 0 {
            break;
        }
        let n = n as usize;
        let mut off = 0usize;
        while off + 19 <= n {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            if reclen < 20 || off + reclen > n {
                break;
            }
            let rec = &buf[off..off + reclen];
            let name_len = rec[19..].iter().position(|&b| b == 0).unwrap_or(rec.len() - 19);
            let name = core::str::from_utf8(&rec[19..19 + name_len]).unwrap_or("?");
            if long {
                out(if rec[18] == sys::DT_DIR { "drwxr-xr-x " } else { "-rw-r--r-- " });
            }
            if rec[18] == sys::DT_DIR && is_tty(sys::STDOUT) {
                out("\x1b[1;34m");
                out(name);
                out("\x1b[0m/");
            } else {
                out(name);
                if rec[18] == sys::DT_DIR {
                    out("/");
                }
            }
            out("\n");
            off += reclen;
        }
    }
    sys::close(fd as usize);
    0
}

fn cmd_cat(args: &[String]) -> i32 {
    if args.is_empty() {
        let mut buf = [0u8; 512];
        loop {
            let n = sys::read(sys::STDIN, &mut buf);
            if n < 0 {
                perror_cmd("cat", None, syscall_errno(n));
                return 1;
            }
            if n == 0 {
                break;
            }
            emit_fd(sys::STDOUT, &buf[..n as usize]);
        }
        return 0;
    }
    let mut status = 0;
    for path in args {
        let fd = sys::open(path.as_bytes(), O_RDONLY);
        if fd < 0 {
            perror_cmd("cat", Some(path), syscall_errno(fd));
            status = 1;
            continue;
        }
        let mut buf = [0u8; 512];
        loop {
            let n = sys::read(fd as usize, &mut buf);
            if n < 0 {
                perror_cmd("cat", Some(path), syscall_errno(n));
                status = 1;
                break;
            }
            if n == 0 {
                break;
            }
            emit_fd(sys::STDOUT, &buf[..n as usize]);
        }
        sys::close(fd as usize);
    }
    status
}

fn cmd_touch(args: &[String]) -> i32 {
    let mut status = 0;
    for path in args {
        let fd = sys::open(path.as_bytes(), O_WRONLY | O_CREAT | O_APPEND);
        if fd < 0 {
            perror_cmd("touch", Some(path), syscall_errno(fd));
            status = 1;
        } else {
            sys::close(fd as usize);
        }
    }
    status
}

fn cmd_mkdir(args: &[String]) -> i32 {
    let mut status = 0;
    for path in args {
        let ret = sys::mkdir(path.as_bytes(), 0o755);
        if ret < 0 {
            perror_cmd("mkdir", Some(path), syscall_errno(ret));
            status = 1;
        }
    }
    status
}

fn cmd_rm(args: &[String]) -> i32 {
    let mut status = 0;
    for path in args {
        if path == "-f" {
            continue;
        }
        let ret = sys::unlink(path.as_bytes());
        if ret < 0 {
            perror_cmd("rm", Some(path), syscall_errno(ret));
            status = 1;
        }
    }
    status
}

fn cmd_cp(src: &str, dst: &str) -> i32 {
    let input = sys::open(src.as_bytes(), O_RDONLY);
    if input < 0 {
        perror_cmd("cp", Some(src), syscall_errno(input));
        return 1;
    }
    let output = sys::open(dst.as_bytes(), O_WRONLY | O_CREAT | O_TRUNC);
    if output < 0 {
        sys::close(input as usize);
        perror_cmd("cp", Some(dst), syscall_errno(output));
        return 1;
    }
    let mut buf = [0u8; 512];
    let mut status = 0;
    loop {
        let n = sys::read(input as usize, &mut buf);
        if n < 0 {
            perror_cmd("cp", Some(src), syscall_errno(n));
            status = 1;
            break;
        }
        if n == 0 {
            break;
        }
        let n = n as usize;
        if sys::write(output as usize, &buf[..n]) != n as isize {
            err("cp: No space left on device\n");
            status = 1;
            break;
        }
    }
    sys::close(output as usize);
    sys::close(input as usize);
    status
}

fn cmd_mv(src: &str, dst: &str) -> i32 {
    let ret = sys::rename(src.as_bytes(), dst.as_bytes());
    if ret < 0 {
        perror_cmd("mv", Some(src), syscall_errno(ret));
        1
    } else {
        0
    }
}

fn cmd_sqrt(arg: &str) -> i32 {
    let value: f64 = arg.parse().unwrap_or(0.0);
    print_f64(qlibc::libm::sqrt(value));
    out("\n");
    0
}

fn cmd_v() {
    out("csh v0.1.0-0010-alpha release\n");
}

fn cmd_version() {
    out("\nCTK shell - CubeOS terminal shell.\n");
    out("version 0.1.0-0010-alpha release (x86_64-cubeos-ctk)\n");
    out("This program from CTK(CubeToolKit) free-software pack.\n");
    out("Copyright (C) 2026 CubeDev team\n");
    out("License GPLv3+: GNU GPL version 3 or later\n");
    out("http://gnu.org/licenses/gpl.html\n");
    out("\n");
    out("You are free to change and redistribute it.\n");
    out("There is NO WARRANTY, to the extent permitted by law.\n");
}

fn cmd_help() {
    out("builtins: help, echo, printf, pwd, cd, ls, cat, touch, mkdir, rm, cp, mv,\n");
    out("          export, unset, set, env, source (.), exit, which, history, jobs, wait,\n");
    out("          clear, sleep, sqrt, version, cubefetch\n");
    out("syntax: ;  &&  ||  |  &  >  >>  <  2>  2>>  2>&1  $VAR  ${VAR}  $(cmd)  quotes\n");
}

fn cmd_cat_plain(path: &str) {
    if let Ok(text) = read_file_string(path) {
        out(text.trim_end());
        out("\n");
    }
}

fn cubefetch() {
    out("\n");
    out("  ______________________    \n");
    out(" /                     /|    root@cubeos\n");
    out("/_____________________/ |   -----------------------\n");
    out("|                     | |   OS: ");
    cmd_cat_plain("/system/info/os-release");
    out("|::::       ::        | |   Host: ");
    cmd_cat_plain("/system/info/comp");
    out("|::         ::   .... | |   Kernel: ");
    cmd_cat_plain("/system/info/kernel-release");
    out("|::   :: :: :::: :''' | |   Uptime: ");
    cmd_cat_plain("/system/info/uptime");
    out("|:::: ::::: :::: .... | |   Shell: ");
    cmd_v();
    out("|     ..... ....      | |   Display: ");
    cmd_cat_plain("/system/info/display");
    out("|     :   : :...      | |   DE: ");
    cmd_cat_plain("/system/info/desk-env");
    out("|     :...: ...:      | /   WM: ");
    cmd_cat_plain("/system/info/win-man");
    out("|_____________________|/    WM Theme: ");
    cmd_cat_plain("/system/info/wm-theme");
    out("                            Theme: ");
    cmd_cat_plain("/system/info/de-theme");
    out("                            Icons: ");
    cmd_cat_plain("/system/info/icons");
    out("                            Font: ");
    cmd_cat_plain("/system/info/font");
    out("                            Cursor: ");
    cmd_cat_plain("/system/info/cursor");
    out("                            Terminal: ");
    cmd_cat_plain("/system/info/term");
    out("                            Terminal Font: ");
    cmd_cat_plain("/system/info/term-font");
    out("                            CPU: ");
    cmd_cat_plain("/system/info/cpu-m");
    out("                            GPU: \n");
}

fn cmd_cd(shell: &mut Shell, arg: Option<&str>) -> i32 {
    let target = match arg {
        Some("-") => shell.get_var("OLDPWD").unwrap_or("/").to_string(),
        Some(path) => path.to_string(),
        None => shell.get_var("HOME").unwrap_or("/").to_string(),
    };
    if target.is_empty() {
        return 0;
    }
    let ret = sys::chdir(target.as_bytes());
    if ret < 0 {
        perror_cmd("cd", Some(&target), syscall_errno(ret));
        return 1;
    }
    let old = shell.get_var("PWD").unwrap_or("/").to_string();
    shell.set_var("OLDPWD", &old);
    let mut cwd = [0u8; 256];
    let n = sys::getcwd(&mut cwd);
    if n > 0 {
        let p = core::str::from_utf8(&cwd[..n as usize]).unwrap_or("/");
        shell.set_var("PWD", p);
    }
    if arg == Some("-") {
        out(shell.get_var("PWD").unwrap_or("/"));
        out("\n");
    }
    0
}

fn cmd_export(shell: &mut Shell, args: &[String]) -> i32 {
    if args.is_empty() {
        for v in shell.vars.iter().filter(|v| v.exported) {
            out("export ");
            out(&v.name);
            out("=");
            out(&v.value);
            out("\n");
        }
        return 0;
    }
    for arg in args {
        if is_assignment(arg) {
            let (k, v) = split_assignment(arg);
            shell.set_var(k, v);
            shell.set_exported(k, true);
        } else if shell.get_var(arg).is_some() {
            shell.set_exported(arg, true);
        } else {
            shell.set_var(arg, "");
            shell.set_exported(arg, true);
        }
    }
    0
}

fn cmd_unset(shell: &mut Shell, args: &[String]) -> i32 {
    for name in args {
        shell.unset_var(name);
    }
    0
}

fn cmd_set(shell: &mut Shell, args: &[String]) -> i32 {
    if args.is_empty() {
        for v in &shell.vars {
            out(&v.name);
            out("=");
            out(&v.value);
            out("\n");
        }
        return 0;
    }
    for arg in args {
        if is_assignment(arg) {
            let (k, v) = split_assignment(arg);
            shell.set_var(k, v);
        }
    }
    0
}

fn cmd_env(shell: &Shell) -> i32 {
    for v in shell.vars.iter().filter(|v| v.exported) {
        out(&v.name);
        out("=");
        out(&v.value);
        out("\n");
    }
    0
}

fn cmd_source(shell: &mut Shell, path: &str) -> i32 {
    if shell.source_depth >= MAX_SOURCE_DEPTH {
        err("csh: source: too many nested files\n");
        return 1;
    }
    match read_file_string(path) {
        Ok(text) => {
            shell.source_depth += 1;
            let status = execute_text(shell, &text);
            shell.source_depth -= 1;
            status
        }
        Err(code) => {
            perror_cmd("source", Some(path), code);
            1
        }
    }
}

fn cmd_jobs(shell: &mut Shell) -> i32 {
    let len = shell.jobs.len();
    for i in 0..len {
        if shell.jobs[i].done.is_none() {
            let mut status = 0i32;
            let pid = shell.jobs[i].pid;
            let ret = sys::waitpid(pid as isize, Some(&mut status), 1);
            if ret == pid as isize {
                shell.jobs[i].done = Some((status >> 8) & 0xFF);
            }
        }
    }
    for (n, job) in shell.jobs.iter().enumerate() {
        out(format!("[{}] ", n + 1).as_str());
        match job.done {
            Some(code) => out(format!("Done({}) ", code).as_str()),
            None => out("Running "),
        }
        out(format!("{}\n", job.cmd).as_str());
    }
    0
}

fn cmd_wait(shell: &mut Shell, args: &[String]) -> i32 {
    if args.is_empty() {
        let jobs: Vec<Job> = shell.jobs.clone();
        let mut last = 0;
        for job in jobs {
            last = if let Some(c) = job.done { c } else { wait_for_pid(job.pid) };
        }
        shell.jobs.clear();
        return last;
    }
    let mut status = 0;
    for arg in args {
        let pid = arg.parse::<i64>().unwrap_or(0);
        if pid > 0 {
            status = wait_for_pid(pid);
            shell.jobs.retain(|j| j.pid != pid);
        }
    }
    status
}

fn cmd_which(shell: &Shell, args: &[String]) -> i32 {
    if args.is_empty() {
        err("usage: which <command>\n");
        return 2;
    }
    let mut status = 0;
    for name in args {
        if builtin_kind(name) {
            out(format!("{}: shell builtin\n", name).as_str());
        } else {
            match resolve_binary(shell, name) {
                Ok(path) => out(format!("{}\n", path).as_str()),
                Err(code) => {
                    perror_cmd("which", Some(name), code);
                    status = 1;
                }
            }
        }
    }
    status
}

fn run_builtin(shell: &mut Shell, words: &[String]) -> i32 {
    let name = words[0].as_str();
    let args = &words[1..];
    match name {
        ":" | "true" => 0,
        "false" => 1,
        "pwd" => cmd_pwd(),
        "echo" => builtin_echo(args),
        "printf" => {
            if args.is_empty() {
                err("printf: usage: printf <format> [args]\n");
                2
            } else {
                print_escaped_format(&args[0], &args[1..]);
                0
            }
        }
        "cd" => cmd_cd(shell, args.first().map(|s| s.as_str())),
        "ls" => {
            let mut long = false;
            let mut path: Option<&str> = None;
            for a in args {
                if a == "-l" {
                    long = true;
                } else if a == "-la" || a == "-al" {
                    long = true;
                } else if path.is_none() {
                    path = Some(a.as_str());
                }
            }
            cmd_ls(path.unwrap_or("."), long)
        }
        "cat" => cmd_cat(args),
        "touch" => {
            if args.is_empty() {
                err("usage: touch <file>...\n");
                2
            } else {
                cmd_touch(args)
            }
        }
        "mkdir" => {
            if args.is_empty() {
                err("usage: mkdir <dir>...\n");
                2
            } else {
                cmd_mkdir(args)
            }
        }
        "rm" => {
            if args.is_empty() {
                err("usage: rm <file>...\n");
                2
            } else {
                cmd_rm(args)
            }
        }
        "cp" => match (args.get(0), args.get(1)) {
            (Some(a), Some(b)) => cmd_cp(a, b),
            _ => { err("usage: cp <src> <dst>\n"); 2 }
        },
        "mv" => match (args.get(0), args.get(1)) {
            (Some(a), Some(b)) => cmd_mv(a, b),
            _ => { err("usage: mv <src> <dst>\n"); 2 }
        },
        "export" => cmd_export(shell, args),
        "unset" => cmd_unset(shell, args),
        "set" => cmd_set(shell, args),
        "env" => cmd_env(shell),
        "source" | "." => {
            if let Some(path) = args.first() {
                cmd_source(shell, path)
            } else {
                err("usage: source <file>\n");
                2
            }
        }
        "exit" => {
            let code = args.first().and_then(|a| a.parse::<i32>().ok()).unwrap_or(shell.last_status);
            shell.exit_requested = Some(code & 0xFF);
            code & 0xFF
        }
        "help" => { cmd_help(); 0 }
        "version" => { cmd_version(); 0 }
        "v" => { cmd_v(); 0 }
        "cubefetch" => { cubefetch(); 0 }
        "sqrt" => match args.first() {
            Some(a) => cmd_sqrt(a),
            None => { err("usage: sqrt <n>\n"); 2 }
        },
        "clear" => {
            out("\x1b[2J\x1b[H");
            0
        }
        "history" => {
            for (i, item) in shell.history.iter().enumerate() {
                out(format!("{}  {}\n", i + 1, item).as_str());
            }
            0
        }
        "jobs" => cmd_jobs(shell),
        "wait" => cmd_wait(shell, args),
        "which" => cmd_which(shell, args),
        "sleep" => {
            let secs = args.first().and_then(|a| a.parse::<i64>().ok()).unwrap_or(0);
            if secs < 0 {
                err("sleep: invalid time interval\n");
                1
            } else {
                let req = sys::TimeSpec { tv_sec: secs, tv_nsec: 0 };
                sys::nanosleep(&req, None);
                0
            }
        }
        _ => {
            perror_cmd(name, None, 2);
            127
        }
    }
}

struct Prepared {
    words: Vec<String>,
    redirs: Vec<Redir>,
}

fn prepare_command(shell: &mut Shell, cmd: &Command) -> Result<Prepared, String> {
    let mut words = expand_words(shell, &cmd.words);
    let mut redirs = Vec::new();
    for r in &cmd.redirs {
        let target = expand_word(shell, &r.target);
        if target.is_empty() {
            return Err("csh: ambiguous redirect".to_string());
        }
        redirs.push(Redir { kind: r.kind, target });
    }
    let mut assign_end = 0usize;
    while assign_end < words.len() && is_assignment(&words[assign_end]) {
        let (k, v) = split_assignment(&words[assign_end]);
        let key = k.to_string();
        let value = v.to_string();
        shell.set_var(&key, &value);
        assign_end += 1;
    }
    if assign_end > 0 {
        words = words.split_off(assign_end);
    }
    Ok(Prepared { words, redirs })
}

fn execute_command(shell: &mut Shell, cmd: &Command, background: bool, in_fd: Option<usize>, out_fd: Option<usize>) -> i32 {
    let prepared = match prepare_command(shell, cmd) {
        Ok(p) => p,
        Err(e) => {
            err(&e);
            err("\n");
            return 2;
        }
    };
    if prepared.words.is_empty() {
        let guard = FdGuard::save();
        if let Some(fd) = in_fd {
            let _ = sys::dup2(fd, 0);
        }
        if let Some(fd) = out_fd {
            let _ = sys::dup2(fd, 1);
        }
        let result = apply_redirs(&prepared.redirs);
        guard.restore();
        if let Err(e) = result {
            err(&e);
            err("\n");
            return 1;
        }
        return 0;
    }
    let name = prepared.words[0].clone();
    let is_builtin = !name.contains('/') && builtin_kind(&name);
    if is_builtin {
        let guard = FdGuard::save();
        if let Some(fd) = in_fd {
            let _ = sys::dup2(fd, 0);
        }
        if let Some(fd) = out_fd {
            let _ = sys::dup2(fd, 1);
        }
        if let Err(e) = apply_redirs(&prepared.redirs) {
            guard.restore();
            err(&e);
            err("\n");
            return 1;
        }
        let status = run_builtin(shell, &prepared.words);
        guard.restore();
        return status;
    }
    let guard = FdGuard::save();
    if let Some(fd) = in_fd {
        let _ = sys::dup2(fd, 0);
    }
    if let Some(fd) = out_fd {
        let _ = sys::dup2(fd, 1);
    }
    if let Err(e) = apply_redirs(&prepared.redirs) {
        guard.restore();
        err(&e);
        err("\n");
        return 1;
    }
    let result = spawn_external(shell, &prepared.words);
    guard.restore();
    match result {
        Ok(pid) => {
            if background {
                shell.jobs.push(Job {
                    pid,
                    cmd: prepared.words.join(" "),
                    done: None,
                });
                0
            } else {
                wait_for_pid(pid)
            }
        }
        Err((code, target)) => {
            perror_cmd(&name, Some(&target), code);
            if code == 2 { 127 } else if code == 8 || code == 13 { 126 } else { 1 }
        }
    }
}

fn raw_command_name(cmd: &Command) -> Option<String> {
    for w in &cmd.words {
        if is_assignment(w) {
            continue;
        }
        let mut s = w.as_str();
        if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
            s = &s[1..s.len() - 1];
        }
        if s.contains('=') && is_assignment(s) {
            continue;
        }
        return Some(s.to_string());
    }
    None
}

fn pipeline_needs_temp(_shell: &mut Shell, commands: &[Command]) -> bool {
    for cmd in commands {
        let name = match raw_command_name(cmd) {
            Some(n) => n,
            None => return true,
        };
        if name.contains('/') {
            continue;
        }
        if name.contains('$') || name.contains('`') || name.contains('(') {
            return true;
        }
        if builtin_kind(&name) {
            return true;
        }
    }
    false
}

fn run_temp_pipeline(shell: &mut Shell, commands: &[Command], _background: bool) -> i32 {
    let mut prev_path: Option<String> = None;
    let mut status = 0i32;
    let count = commands.len();
    for i in 0..count {
        let out_path = if i + 1 < count { Some(temp_path("pipe")) } else { None };
        let in_fd = match &prev_path {
            Some(p) => {
                let fd = sys::open(p.as_bytes(), O_RDONLY);
                if fd < 0 {
                    perror_cmd("csh", Some(p), syscall_errno(fd));
                    return 1;
                }
                Some(fd as usize)
            }
            None => None,
        };
        let out_fd = match &out_path {
            Some(p) => {
                let fd = sys::open(p.as_bytes(), O_WRONLY | O_CREAT | O_TRUNC);
                if fd < 0 {
                    if let Some(f) = in_fd { sys::close(f); }
                    perror_cmd("csh", Some(p), syscall_errno(fd));
                    return 1;
                }
                Some(fd as usize)
            }
            None => None,
        };
        status = execute_command(shell, &commands[i], false, in_fd, out_fd);
        if let Some(f) = in_fd { sys::close(f); }
        if let Some(f) = out_fd { sys::close(f); }
        if let Some(p) = prev_path.take() {
            let _ = sys::unlink(p.as_bytes());
        }
        prev_path = out_path;
        if shell.exit_requested.is_some() {
            break;
        }
    }
    if let Some(p) = prev_path {
        let _ = sys::unlink(p.as_bytes());
    }
    status
}

fn run_external_pipeline(shell: &mut Shell, commands: &[Command], background: bool) -> i32 {
    let count = commands.len();
    let mut prev_read: Option<usize> = None;
    let mut pids: Vec<i64> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut status = 0i32;
    let mut failed = false;

    for i in 0..count {
        let next = if i + 1 < count {
            let mut fds = [0i32; 2];
            if sys::pipe(&mut fds) < 0 {
                perror_cmd("csh", None, 24);
                failed = true;
                break;
            }
            Some((fds[0] as usize, fds[1] as usize))
        } else {
            None
        };
        let prepared = match prepare_command(shell, &commands[i]) {
            Ok(p) => p,
            Err(e) => {
                err(&e);
                err("\n");
                failed = true;
                if let Some((r, w)) = next { sys::close(r); sys::close(w); }
                break;
            }
        };
        if prepared.words.is_empty() {
            failed = true;
            if let Some((r, w)) = next { sys::close(r); sys::close(w); }
            break;
        }
        let guard = FdGuard::save();
        if let Some(rfd) = prev_read.take() {
            let _ = sys::dup2(rfd, 0);
            sys::close(rfd);
        }
        if let Some((_, wfd)) = next {
            let _ = sys::dup2(wfd, 1);
            sys::close(wfd);
        }
        if let Err(e) = apply_redirs(&prepared.redirs) {
            guard.restore();
            err(&e);
            err("\n");
            if let Some((r, _)) = next { sys::close(r); }
            failed = true;
            break;
        }
        let spawned = spawn_external(shell, &prepared.words);
        guard.restore();
        match spawned {
            Ok(pid) => {
                pids.push(pid);
                names.push(prepared.words.join(" "));
                if let Some((rfd, _)) = next {
                    prev_read = Some(rfd);
                }
            }
            Err((code, target)) => {
                perror_cmd(&prepared.words[0], Some(&target), code);
                status = if code == 2 { 127 } else if code == 8 || code == 13 { 126 } else { 1 };
                if let Some((r, _)) = next { sys::close(r); }
                failed = true;
                break;
            }
        }
    }
    if let Some(rfd) = prev_read.take() {
        sys::close(rfd);
    }
    if background {
        for (pid, name) in pids.into_iter().zip(names.into_iter()) {
            shell.jobs.push(Job { pid, cmd: name, done: None });
        }
        return 0;
    }
    let mut last = status;
    let total = pids.len();
    for (i, pid) in pids.into_iter().enumerate() {
        let st = wait_for_pid(pid);
        if !failed && i + 1 == total {
            last = st;
        }
    }
    last
}

fn any_builtin(shell: &mut Shell, commands: &[Command]) -> bool {
    pipeline_needs_temp(shell, commands)
}

fn run_pipeline(shell: &mut Shell, pipeline: &Pipeline) -> i32 {
    if pipeline.commands.is_empty() {
        return 0;
    }
    // builtin в фоне нельзя выполнять в текущем процессе, иначе оболочка ждёт его
    if pipeline.background && any_builtin(shell, &pipeline.commands) {
        let label = pipeline
            .commands
            .iter()
            .map(|c| c.words.join(" "))
            .collect::<Vec<_>>()
            .join(" | ");
        let pid = sys::fork();
        if pid < 0 {
            perror_cmd("csh", None, syscall_errno(pid));
            return 1;
        }
        if pid == 0 {
            let status = if pipeline.commands.len() == 1 {
                execute_command(shell, &pipeline.commands[0], false, None, None)
            } else {
                run_temp_pipeline(shell, &pipeline.commands, false)
            };
            sys::exit(status as usize);
        }
        shell.jobs.push(Job { pid: pid as i64, cmd: label, done: None });
        return 0;
    }
    if pipeline.commands.len() == 1 {
        return execute_command(shell, &pipeline.commands[0], pipeline.background, None, None);
    }
    // для пайпов с builtin используем временные файлы, чтобы не блокировать себя же
    if any_builtin(shell, &pipeline.commands) {
        run_temp_pipeline(shell, &pipeline.commands, pipeline.background)
    } else {
        run_external_pipeline(shell, &pipeline.commands, pipeline.background)
    }
}

fn execute_text(shell: &mut Shell, text: &str) -> i32 {
    let mut status = shell.last_status;
    for line in text.lines() {
        if shell.exit_requested.is_some() {
            break;
        }
        let line = line.trim_end_matches('\r');
        let entries = match parse_line(line) {
            Ok(e) => e,
            Err(e) => {
                err(&format!("csh: {}\n", e));
                shell.last_status = 2;
                continue;
            }
        };
        for entry in entries {
            if shell.exit_requested.is_some() {
                break;
            }
            let should_run = match entry.conn {
                Conn::Always => true,
                Conn::And => shell.last_status == 0,
                Conn::Or => shell.last_status != 0,
            };
            if should_run {
                status = run_pipeline(shell, &entry.pipeline);
                shell.last_status = status;
            }
        }
    }
    status
}

fn build_prompt(shell: &mut Shell) -> String {
    let raw = shell.get_var("PS1").unwrap_or("# ").to_string();
    expand_word(shell, &raw)
}

fn read_byte() -> Option<u8> {
    loop {
        let mut b = [0u8; 1];
        let n = sys::read(sys::STDIN, &mut b);
        if n == 1 {
            return Some(b[0]);
        }
        if n == 0 {
            return None;
        }
        if n < 0 && n != -4 && n != -11 {
            return None;
        }
        core::hint::spin_loop();
    }
}

enum ReadResult {
    Line(String),
    Canceled,
    Eof,
}

fn redraw_line(prompt: &str, bytes: &[u8]) {
    out("\r\x1b[2K");
    write_all(sys::STDOUT, prompt.as_bytes());
    write_all(sys::STDOUT, bytes);
}

fn read_line(shell: &mut Shell, prompt: &str) -> ReadResult {
    let mut bytes: Vec<u8> = Vec::new();
    let mut hist_pos = shell.history.len();
    loop {
        let ch = match read_byte() {
            Some(c) => c,
            None => return ReadResult::Eof,
        };
        match ch {
            b'\n' | b'\r' => {
                let line = String::from_utf8_lossy(&bytes).into_owned();
                if !line.trim().is_empty() {
                    if shell.history.last().map(|s| s.as_str()) != Some(line.as_str()) {
                        shell.history.push(line.clone());
                        if shell.history.len() > MAX_HISTORY {
                            shell.history.remove(0);
                        }
                    }
                }
                return ReadResult::Line(line);
            }
            0x03 => {
                write_all(sys::STDOUT, b"^C\r\n");
                return ReadResult::Canceled;
            }
            0x04 => {
                if bytes.is_empty() {
                    write_all(sys::STDOUT, b"\r\n");
                    return ReadResult::Eof;
                }
            }
            0x7f | 0x08 => {
                if !bytes.is_empty() {
                    bytes.pop();
                    write_all(sys::STDOUT, b"\x08 \x08");
                }
            }
            0x0c => {
                write_all(sys::STDOUT, b"\x1b[2J\x1b[H");
                redraw_line(prompt, &bytes);
            }
            0x1b => {
                if let Some(b'[') = read_byte() {
                    if let Some(code) = read_byte() {
                        match code {
                            b'A' => {
                                if hist_pos > 0 {
                                    hist_pos -= 1;
                                    bytes = shell.history[hist_pos].as_bytes().to_vec();
                                    redraw_line(prompt, &bytes);
                                }
                            }
                            b'B' => {
                                if hist_pos + 1 < shell.history.len() {
                                    hist_pos += 1;
                                    bytes = shell.history[hist_pos].as_bytes().to_vec();
                                } else {
                                    hist_pos = shell.history.len();
                                    bytes.clear();
                                }
                                redraw_line(prompt, &bytes);
                            }
                            _ => {}
                        }
                    }
                }
            }
            0x15 => {
                while let Some(_) = bytes.pop() {
                    write_all(sys::STDOUT, b"\x08 \x08");
                }
            }
            c if (0x20..0x7f).contains(&c) || c >= 0x80 => {
                if bytes.len() < MAX_LINE {
                    bytes.push(c);
                }
            }
            _ => {}
        }
    }
}

fn reap_background(shell: &mut Shell) {
    let len = shell.jobs.len();
    for i in 0..len {
        if shell.jobs[i].done.is_none() {
            let pid = shell.jobs[i].pid;
            let mut status = 0i32;
            let ret = sys::waitpid(pid as isize, Some(&mut status), 1);
            if ret == pid as isize {
                shell.jobs[i].done = Some((status >> 8) & 0xFF);
            }
        }
    }
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let mut shell = Shell::new();
    let mut cwd = [0u8; 256];
    let n = sys::getcwd(&mut cwd);
    if n > 0 {
        let p = core::str::from_utf8(&cwd[..n as usize]).unwrap_or("/");
        shell.set_var("PWD", p);
    }
    out("\nCubeShell (csh). Type 'help' for commands.\n");
    let status = match shell.get_var("PS1").map(|s| s.to_string()) {
        Some(_) => 0,
        None => 0,
    };
    let _ = status;
    loop {
        reap_background(&mut shell);
        let prompt = build_prompt(&mut shell);
        write_all(sys::STDOUT, prompt.as_bytes());
        match read_line(&mut shell, &prompt) {
            ReadResult::Eof => {
                shell.exit_requested = Some(shell.last_status);
            }
            ReadResult::Canceled => {
                shell.last_status = 130;
            }
            ReadResult::Line(line) => {
                let line = line.trim().to_string();
                if line.is_empty() {
                    continue;
                }
                execute_text(&mut shell, &line);
            }
        }
        if let Some(code) = shell.exit_requested {
            sys::exit(code as usize);
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    err("csh: panic\n");
    sys::exit(1)
}
