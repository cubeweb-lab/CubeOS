// Реализация POSIX регулярных выражений (regex.h).
//
// Поддерживается практическое подмножество ERE и BRE: литералы, '.', классы
// символов (включая [:alpha:] и т. п.), '*', '+', '?', '{m,n}', группы,
// альтернатива '|' и якоря '^'/'$'. Используется возвратный (backtracking)
// автомат; приоритет — «самое левое» совпадение.
// Редактировал: CubeDev

use crate::stdlib::{free, malloc};
use crate::string::strlen;

// Флаги компиляции (совпадают с regex.h).
const REG_EXTENDED: i32 = 1;
const REG_ICASE: i32 = 2;
const REG_NEWLINE: i32 = 4;
const REG_NOSUB: i32 = 8;

// Флаги выполнения.
const REG_NOTBOL: i32 = 1;
const REG_NOTEOL: i32 = 2;

// Коды ошибок (совпадают с regex.h).
const REG_NOMATCH: i32 = 1;
const REG_BADPAT: i32 = 2;
const REG_ECTYPE: i32 = 4;
const REG_EESCAPE: i32 = 5;
const REG_EBRACK: i32 = 7;
const REG_EPAREN: i32 = 8;
const REG_EBRACE: i32 = 9;
const REG_BADBR: i32 = 10;
const REG_ERANGE: i32 = 11;
const REG_ESPACE: i32 = 12;
const REG_BADRPT: i32 = 13;

const INF: u16 = u16::MAX;
const MAX_GROUPS: usize = 9;
const MAX_PROG: usize = 512;
const MAX_NODES: usize = 256;
const MAX_CLASSES: usize = 32;

// ---------------------------------------------------------------- Структуры

#[repr(C)]
pub struct RegexT {
    pub re_nsub: usize,
    pub opaque: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RegMatch {
    pub rm_so: i64,
    pub rm_eo: i64,
}

// Виды узлов AST.
const N_EMPTY: u8 = 0;
const N_CHAR: u8 = 1;
const N_ANY: u8 = 2;
const N_CLASS: u8 = 3;
const N_START: u8 = 4;
const N_END: u8 = 5;
const N_CONCAT: u8 = 6;
const N_ALT: u8 = 7;
const N_REPEAT: u8 = 8;
const N_GROUP: u8 = 9;

#[derive(Clone, Copy)]
struct Node {
    kind: u8,
    a: u16,
    b: u16,
    rep_min: u16,
    rep_max: u16,
}

const NODE_ZERO: Node = Node { kind: N_EMPTY, a: 0, b: 0, rep_min: 0, rep_max: 0 };

// Код операций автомата.
const OP_NOP: u8 = 0;
const OP_CHAR: u8 = 1;
const OP_ANY: u8 = 2;
const OP_CLASS: u8 = 3;
const OP_START: u8 = 4;
const OP_END: u8 = 5;
const OP_SPLIT: u8 = 6;
const OP_SAVE: u8 = 7;
const OP_MATCH: u8 = 8;

#[derive(Clone, Copy)]
struct Inst {
    op: u8,
    a: u16,
    b: u16,
    c: u8,
}

const INST_ZERO: Inst = Inst { op: OP_NOP, a: 0, b: 0, c: 0 };

#[derive(Clone, Copy)]
struct Class {
    bits: [u64; 4],
    neg: u8,
}

impl Class {
    const fn zero() -> Self {
        Class { bits: [0; 4], neg: 0 }
    }

    fn set(&mut self, c: u8) {
        self.bits[(c >> 6) as usize] |= 1u64 << (c & 63);
    }

    fn contains(&self, c: u8) -> bool {
        let hit = self.bits[(c >> 6) as usize] & (1u64 << (c & 63)) != 0;
        if self.neg != 0 { !hit } else { hit }
    }

    fn matches(&self, c: u8, icase: bool) -> bool {
        if self.contains(c) {
            return true;
        }
        if icase {
            let sw = if c.is_ascii_lowercase() {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            };
            if self.contains(sw) {
                return true;
            }
        }
        false
    }
}

// ---------------------------------------------------------------- Компилятор

struct Compiled {
    nodes: [Node; MAX_NODES],
    node_count: u16,
    prog: [Inst; MAX_PROG],
    prog_len: u16,
    classes: [Class; MAX_CLASSES],
    class_count: u16,
    entry: u16,
    nsub: usize,
    group_count: u16,
    icase: bool,
    newline: bool,
}

impl Compiled {
    fn new_in_place(p: *mut Compiled) {
        unsafe { core::ptr::write_bytes(p as *mut u8, 0, core::mem::size_of::<Compiled>()) };
    }

    fn add_node(&mut self, n: Node) -> Result<u16, i32> {
        if self.node_count as usize >= MAX_NODES {
            return Err(REG_ESPACE);
        }
        let i = self.node_count;
        self.nodes[i as usize] = n;
        self.node_count += 1;
        Ok(i)
    }

    fn emit(&mut self, inst: Inst) -> Result<u16, i32> {
        if self.prog_len as usize >= MAX_PROG {
            return Err(REG_ESPACE);
        }
        let i = self.prog_len;
        self.prog[i as usize] = inst;
        self.prog_len += 1;
        Ok(i)
    }

    // ------------------------------------------------------------ Парсер

    fn at_branch_end(&self, pat: &[u8], pos: usize, ext: bool) -> bool {
        if pos >= pat.len() {
            return true;
        }
        let c = pat[pos];
        if ext {
            c == b'|' || c == b')'
        } else if c == b'\\' && pos + 1 < pat.len() {
            pat[pos + 1] == b'|' || pat[pos + 1] == b')'
        } else {
            false
        }
    }

    fn parse_alt(&mut self, pat: &[u8], pos: &mut usize, cflags: i32) -> Result<u16, i32> {
        let ext = cflags & REG_EXTENDED != 0;
        let mut left = self.parse_concat(pat, pos, cflags)?;
        loop {
            let is_alt = if ext {
                *pos < pat.len() && pat[*pos] == b'|'
            } else {
                *pos + 1 < pat.len() && pat[*pos] == b'\\' && pat[*pos + 1] == b'|'
            };
            if !is_alt {
                break;
            }
            *pos += if ext { 1 } else { 2 };
            let right = self.parse_concat(pat, pos, cflags)?;
            left = self.add_node(Node {
                kind: N_ALT,
                a: left,
                b: right,
                rep_min: 0,
                rep_max: 0,
            })?;
        }
        Ok(left)
    }

    fn parse_concat(&mut self, pat: &[u8], pos: &mut usize, cflags: i32) -> Result<u16, i32> {
        let mut list: Option<u16> = None;
        while !self.at_branch_end(pat, *pos, cflags & REG_EXTENDED != 0) {
            let atom = self.parse_repeat(pat, pos, cflags)?;
            list = Some(match list {
                None => atom,
                Some(prev) => self.add_node(Node {
                    kind: N_CONCAT,
                    a: prev,
                    b: atom,
                    rep_min: 0,
                    rep_max: 0,
                })?,
            });
        }
        match list {
            Some(v) => Ok(v),
            None => self.add_node(NODE_ZERO),
        }
    }

    fn parse_repeat(&mut self, pat: &[u8], pos: &mut usize, cflags: i32) -> Result<u16, i32> {
        let ext = cflags & REG_EXTENDED != 0;
        let atom = self.parse_atom(pat, pos, cflags)?;
        let mut quant: Option<(u16, u16)> = None;
        if *pos < pat.len() {
            let c = pat[*pos];
            if c == b'*' {
                *pos += 1;
                quant = Some((0, INF));
            } else if ext && c == b'+' {
                *pos += 1;
                quant = Some((1, INF));
            } else if ext && c == b'?' {
                *pos += 1;
                quant = Some((0, 1));
            } else if ext && c == b'{' {
                let (mn, mx) = self.parse_bounds(pat, pos)?;
                quant = Some((mn, mx));
            } else if !ext && c == b'\\' && *pos + 1 < pat.len() {
                let e = pat[*pos + 1];
                if e == b'+' {
                    *pos += 2;
                    quant = Some((1, INF));
                } else if e == b'?' {
                    *pos += 2;
                    quant = Some((0, 1));
                } else if e == b'{' {
                    *pos += 1; // пропускаем '\'
                    let (mn, mx) = self.parse_bounds(pat, pos)?;
                    quant = Some((mn, mx));
                }
            }
        }
        match quant {
            Some((mn, mx)) => self.add_node(Node {
                kind: N_REPEAT,
                a: atom,
                b: 0,
                rep_min: mn,
                rep_max: mx,
            }),
            None => Ok(atom),
        }
    }

    fn parse_bounds(&mut self, pat: &[u8], pos: &mut usize) -> Result<(u16, u16), i32> {
        // *pos указывает на '{'
        if *pos >= pat.len() || pat[*pos] != b'{' {
            return Err(REG_BADBR);
        }
        *pos += 1;
        let mut min: u32 = 0;
        let mut has_min = false;
        while *pos < pat.len() && pat[*pos].is_ascii_digit() {
            min = min.saturating_mul(10).saturating_add((pat[*pos] - b'0') as u32);
            has_min = true;
            *pos += 1;
        }
        if !has_min {
            return Err(REG_BADBR);
        }
        let mut max: u32 = min;
        if *pos < pat.len() && pat[*pos] == b',' {
            *pos += 1;
            if *pos < pat.len() && pat[*pos].is_ascii_digit() {
                max = 0;
                while *pos < pat.len() && pat[*pos].is_ascii_digit() {
                    max = max.saturating_mul(10).saturating_add((pat[*pos] - b'0') as u32);
                    *pos += 1;
                }
            } else {
                max = u32::MAX;
            }
        }
        if *pos >= pat.len() || pat[*pos] != b'}' {
            return Err(REG_EBRACE);
        }
        *pos += 1;
        if max != u32::MAX && max < min {
            return Err(REG_BADBR);
        }
        let mn = min.min(INF as u32) as u16;
        let mx = if max == u32::MAX { INF } else { max.min(INF as u32) as u16 };
        Ok((mn, mx))
    }

    fn parse_atom(&mut self, pat: &[u8], pos: &mut usize, cflags: i32) -> Result<u16, i32> {
        let ext = cflags & REG_EXTENDED != 0;
        if *pos >= pat.len() {
            return self.add_node(NODE_ZERO);
        }
        let c = pat[*pos];
        if ext {
            match c {
                b'(' => {
                    *pos += 1;
                    let child = self.parse_alt(pat, pos, cflags)?;
                    if *pos >= pat.len() || pat[*pos] != b')' {
                        return Err(REG_EPAREN);
                    }
                    *pos += 1;
                    return self.make_group(child);
                }
                b')' | b'|' => return Err(REG_EPAREN),
                b'[' => return self.parse_class(pat, pos, cflags),
                b'.' => {
                    *pos += 1;
                    return self.add_node(Node { kind: N_ANY, a: 0, b: 0, rep_min: 0, rep_max: 0 });
                }
                b'^' => {
                    *pos += 1;
                    return self.add_node(Node { kind: N_START, a: 0, b: 0, rep_min: 0, rep_max: 0 });
                }
                b'$' => {
                    *pos += 1;
                    return self.add_node(Node { kind: N_END, a: 0, b: 0, rep_min: 0, rep_max: 0 });
                }
                b'*' | b'+' | b'?' => return Err(REG_BADRPT),
                b'\\' => return self.parse_escape_atom(pat, pos),
                _ => {
                    *pos += 1;
                    return self.add_node(Node {
                        kind: N_CHAR,
                        a: c as u16,
                        b: 0,
                        rep_min: 0,
                        rep_max: 0,
                    });
                }
            }
        }
        // Базовые регулярные выражения (BRE).
        match c {
            b'[' => self.parse_class(pat, pos, cflags),
            b'.' => {
                *pos += 1;
                self.add_node(Node { kind: N_ANY, a: 0, b: 0, rep_min: 0, rep_max: 0 })
            }
            b'^' => {
                *pos += 1;
                self.add_node(Node { kind: N_START, a: 0, b: 0, rep_min: 0, rep_max: 0 })
            }
            b'$' => {
                *pos += 1;
                self.add_node(Node { kind: N_END, a: 0, b: 0, rep_min: 0, rep_max: 0 })
            }
            b'*' => Err(REG_BADRPT),
            b'\\' => {
                if *pos + 1 < pat.len() && pat[*pos + 1] == b'(' {
                    *pos += 2;
                    let child = self.parse_alt(pat, pos, cflags)?;
                    if *pos + 1 >= pat.len() || pat[*pos] != b'\\' || pat[*pos + 1] != b')' {
                        return Err(REG_EPAREN);
                    }
                    *pos += 2;
                    self.make_group(child)
                } else {
                    self.parse_escape_atom(pat, pos)
                }
            }
            _ => {
                *pos += 1;
                self.add_node(Node {
                    kind: N_CHAR,
                    a: c as u16,
                    b: 0,
                    rep_min: 0,
                    rep_max: 0,
                })
            }
        }
    }

    fn make_group(&mut self, child: u16) -> Result<u16, i32> {
        if self.group_count as usize >= MAX_GROUPS {
            return Err(REG_ESPACE);
        }
        self.group_count += 1;
        let idx = self.group_count;
        self.add_node(Node {
            kind: N_GROUP,
            a: idx,
            b: child,
            rep_min: 0,
            rep_max: 0,
        })
    }

    fn parse_escape_atom(&mut self, pat: &[u8], pos: &mut usize) -> Result<u16, i32> {
        // *pos указывает на '\'
        if *pos + 1 >= pat.len() {
            return Err(REG_EESCAPE);
        }
        let e = pat[*pos + 1];
        *pos += 2;
        // GNU-классы \d \D \w \W \s \S.
        let mut cls = Class::zero();
        match e {
            b'd' => { for c in b'0'..=b'9' { cls.set(c); } }
            b'D' => { cls.neg = 1; for c in b'0'..=b'9' { cls.set(c); } }
            b'w' => { for c in b'0'..=b'9' { cls.set(c); } for c in b'a'..=b'z' { cls.set(c); } for c in b'A'..=b'Z' { cls.set(c); } cls.set(b'_'); }
            b'W' => { cls.neg = 1; for c in b'0'..=b'9' { cls.set(c); } for c in b'a'..=b'z' { cls.set(c); } for c in b'A'..=b'Z' { cls.set(c); } cls.set(b'_'); }
            b's' => { for c in [b' ', b'\t', b'\n', b'\r', 0x0b, 0x0c] { cls.set(c); } }
            b'S' => { cls.neg = 1; for c in [b' ', b'\t', b'\n', b'\r', 0x0b, 0x0c] { cls.set(c); } }
            _ => {
                let ch = unescape(e);
                return self.add_node(Node {
                    kind: N_CHAR,
                    a: ch as u16,
                    b: 0,
                    rep_min: 0,
                    rep_max: 0,
                });
            }
        }
        self.store_class(cls)
    }

    fn store_class(&mut self, cls: Class) -> Result<u16, i32> {
        if self.class_count as usize >= MAX_CLASSES {
            return Err(REG_ESPACE);
        }
        let i = self.class_count;
        self.classes[i as usize] = cls;
        self.class_count += 1;
        self.add_node(Node {
            kind: N_CLASS,
            a: i,
            b: 0,
            rep_min: 0,
            rep_max: 0,
        })
    }

    fn parse_class(&mut self, pat: &[u8], pos: &mut usize, _cflags: i32) -> Result<u16, i32> {
        // *pos указывает на '['
        *pos += 1;
        let mut cls = Class::zero();
        if *pos < pat.len() && pat[*pos] == b'^' {
            cls.neg = 1;
            *pos += 1;
        }
        let mut first = true;
        loop {
            if *pos >= pat.len() {
                return Err(REG_EBRACK);
            }
            let c = pat[*pos];
            if c == b']' && !first {
                *pos += 1;
                break;
            }
            first = false;
            // Именованные классы [:alpha:]
            if c == b'[' && *pos + 1 < pat.len() && pat[*pos + 1] == b':' {
                if let Some((name, newpos)) = read_named_class(pat, *pos + 2) {
                    add_named_class(&mut cls, name)?;
                    *pos = newpos;
                    continue;
                }
            }
            let lo = if c == b'\\' && *pos + 1 < pat.len() {
                *pos += 1;
                unescape(pat[*pos])
            } else {
                c
            };
            *pos += 1;
            if *pos + 1 < pat.len() && pat[*pos] == b'-' && pat[*pos + 1] != b']' {
                *pos += 1;
                let hi = if pat[*pos] == b'\\' && *pos + 1 < pat.len() {
                    *pos += 1;
                    unescape(pat[*pos])
                } else {
                    pat[*pos]
                };
                *pos += 1;
                if hi < lo {
                    return Err(REG_ERANGE);
                }
                let mut ch = lo;
                loop {
                    cls.set(ch);
                    if ch == hi {
                        break;
                    }
                    ch += 1;
                }
            } else {
                cls.set(lo);
            }
        }
        self.store_class(cls)
    }

    // ------------------------------------------------------------ Компиляция в автомат

    fn compile(&mut self, idx: u16, next: u16) -> Result<u16, i32> {
        let n = self.nodes[idx as usize];
        match n.kind {
            N_EMPTY => Ok(next),
            N_CHAR => self.emit(Inst { op: OP_CHAR, a: next, b: 0, c: n.a as u8 }),
            N_ANY => self.emit(Inst { op: OP_ANY, a: next, b: 0, c: 0 }),
            N_CLASS => self.emit(Inst { op: OP_CLASS, a: next, b: n.a, c: 0 }),
            N_START => self.emit(Inst { op: OP_START, a: next, b: 0, c: 0 }),
            N_END => self.emit(Inst { op: OP_END, a: next, b: 0, c: 0 }),
            N_CONCAT => {
                let nb = self.compile(n.b, next)?;
                self.compile(n.a, nb)
            }
            N_ALT => {
                let pa = self.compile(n.a, next)?;
                let pb = self.compile(n.b, next)?;
                self.emit(Inst { op: OP_SPLIT, a: pa, b: pb, c: 0 })
            }
            N_GROUP => {
                let close = self.emit(Inst { op: OP_SAVE, a: next, b: n.a * 2 + 1, c: 0 })?;
                let inner = self.compile(n.b, close)?;
                self.emit(Inst { op: OP_SAVE, a: inner, b: n.a * 2, c: 0 })
            }
            N_REPEAT => self.compile_repeat(n.a, n.rep_min, n.rep_max, next),
            _ => Ok(next),
        }
    }

    fn compile_repeat(&mut self, node: u16, mn: u16, mx: u16, next: u16) -> Result<u16, i32> {
        if mx == INF {
            if mn == 0 {
                let split = self.emit(Inst { op: OP_SPLIT, a: 0, b: 0, c: 0 })?;
                let body = self.compile(node, split)?;
                self.prog[split as usize] = Inst { op: OP_SPLIT, a: body, b: next, c: 0 };
                Ok(split)
            } else {
                let star = self.compile_repeat(node, 0, INF, next)?;
                let mut entry = star;
                for _ in 0..mn {
                    entry = self.compile(node, entry)?;
                }
                Ok(entry)
            }
        } else {
            let mut entry = next;
            let extra = mx - mn;
            for _ in 0..extra {
                let inner = self.compile(node, entry)?;
                entry = self.emit(Inst { op: OP_SPLIT, a: inner, b: entry, c: 0 })?;
            }
            for _ in 0..mn {
                entry = self.compile(node, entry)?;
            }
            Ok(entry)
        }
    }

    fn build(&mut self, pat: &[u8], cflags: i32) -> Result<(), i32> {
        self.icase = cflags & REG_ICASE != 0;
        self.newline = cflags & REG_NEWLINE != 0;
        let mut pos = 0usize;
        let root = self.parse_alt(pat, &mut pos, cflags)?;
        if pos < pat.len() {
            return Err(REG_EPAREN);
        }
        self.nsub = self.group_count as usize;
        let m = self.emit(Inst { op: OP_MATCH, a: 0, b: 0, c: 0 })?;
        let save1 = self.emit(Inst { op: OP_SAVE, a: m, b: 1, c: 0 })?;
        let body = self.compile(root, save1)?;
        let save0 = self.emit(Inst { op: OP_SAVE, a: body, b: 0, c: 0 })?;
        self.entry = save0;
        Ok(())
    }

    // ------------------------------------------------------------ Сопоставление

    fn run(
        &self,
        pc: u16,
        sp: usize,
        text: &[u8],
        caps: &mut [usize],
        eflags: i32,
        depth: u32,
    ) -> bool {
        if depth > 1_000_000 {
            return false;
        }
        let inst = self.prog[pc as usize];
        match inst.op {
            OP_CHAR => {
                if sp < text.len() && char_eq(text[sp], inst.c, self.icase) {
                    self.run(inst.a, sp + 1, text, caps, eflags, depth + 1)
                } else {
                    false
                }
            }
            OP_ANY => {
                if sp < text.len() && !(self.newline && text[sp] == b'\n') {
                    self.run(inst.a, sp + 1, text, caps, eflags, depth + 1)
                } else {
                    false
                }
            }
            OP_CLASS => {
                if sp < text.len() && self.classes[inst.b as usize].matches(text[sp], self.icase) {
                    self.run(inst.a, sp + 1, text, caps, eflags, depth + 1)
                } else {
                    false
                }
            }
            OP_START => {
                let at_start = sp == 0 && eflags & REG_NOTBOL == 0;
                let at_line = self.newline && sp > 0 && text[sp - 1] == b'\n';
                if at_start || at_line {
                    self.run(inst.a, sp, text, caps, eflags, depth + 1)
                } else {
                    false
                }
            }
            OP_END => {
                let at_end = sp == text.len() && eflags & REG_NOTEOL == 0;
                let at_line = self.newline && sp < text.len() && text[sp] == b'\n';
                if at_end || at_line {
                    self.run(inst.a, sp, text, caps, eflags, depth + 1)
                } else {
                    false
                }
            }
            OP_SPLIT => {
                self.run(inst.a, sp, text, caps, eflags, depth + 1)
                    || self.run(inst.b, sp, text, caps, eflags, depth + 1)
            }
            OP_SAVE => {
                let slot = inst.b as usize;
                if slot >= caps.len() {
                    return self.run(inst.a, sp, text, caps, eflags, depth + 1);
                }
                let old = caps[slot];
                caps[slot] = sp;
                if self.run(inst.a, sp, text, caps, eflags, depth + 1) {
                    true
                } else {
                    caps[slot] = old;
                    false
                }
            }
            OP_MATCH => true,
            _ => false,
        }
    }
}

fn char_eq(a: u8, b: u8, icase: bool) -> bool {
    if a == b {
        return true;
    }
    if icase {
        a.eq_ignore_ascii_case(&b)
    } else {
        false
    }
}

fn unescape(e: u8) -> u8 {
    match e {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'f' => 0x0c,
        b'v' => 0x0b,
        b'a' => 0x07,
        b'0' => 0,
        _ => e,
    }
}

fn read_named_class(pat: &[u8], start: usize) -> Option<(&[u8], usize)> {
    let mut i = start;
    while i + 1 < pat.len() {
        if pat[i] == b':' && pat[i + 1] == b']' {
            return Some((&pat[start..i], i + 2));
        }
        i += 1;
    }
    None
}

fn add_named_class(cls: &mut Class, name: &[u8]) -> Result<(), i32> {
    let mut add = |f: fn(u8) -> bool| {
        for c in 0u16..=255 {
            if f(c as u8) {
                cls.set(c as u8);
            }
        }
    };
    match name {
        b"alpha" => add(|c| c.is_ascii_alphabetic()),
        b"digit" => add(|c| c.is_ascii_digit()),
        b"alnum" => add(|c| c.is_ascii_alphanumeric()),
        b"space" => add(|c| c.is_ascii_whitespace() || c == 0x0b),
        b"lower" => add(|c| c.is_ascii_lowercase()),
        b"upper" => add(|c| c.is_ascii_uppercase()),
        b"punct" => add(|c| c.is_ascii_punctuation()),
        b"xdigit" => add(|c| c.is_ascii_hexdigit()),
        b"blank" => add(|c| c == b' ' || c == b'\t'),
        b"cntrl" => add(|c| c.is_ascii_control()),
        b"print" => add(|c| c == b' ' || c.is_ascii_graphic()),
        b"graph" => add(|c| c.is_ascii_graphic()),
        _ => return Err(REG_ECTYPE),
    }
    Ok(())
}

// ---------------------------------------------------------------- Публичный API

unsafe fn cstr(p: *const u8) -> &'static [u8] {
    if p.is_null() {
        return &[];
    }
    core::slice::from_raw_parts(p, strlen(p))
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn regcomp(preg: *mut RegexT, pattern: *const u8, cflags: i32) -> i32 {
    if preg.is_null() || pattern.is_null() {
        return REG_BADPAT;
    }
    let pat = cstr(pattern);
    let p = malloc(core::mem::size_of::<Compiled>()) as *mut Compiled;
    if p.is_null() {
        return REG_ESPACE;
    }
    Compiled::new_in_place(p);
    let c = &mut *p;
    match c.build(pat, cflags) {
        Ok(()) => {
            (*preg).re_nsub = c.nsub;
            (*preg).opaque = p as *mut u8;
            0
        }
        Err(e) => {
            free(p as *mut u8);
            (*preg).re_nsub = 0;
            (*preg).opaque = core::ptr::null_mut();
            e
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn regexec(
    preg: *const RegexT,
    string: *const u8,
    nmatch: usize,
    pmatch: *mut RegMatch,
    eflags: i32,
) -> i32 {
    if preg.is_null() || string.is_null() || (*preg).opaque.is_null() {
        return REG_NOMATCH;
    }
    let c = &*((*preg).opaque as *const Compiled);
    let text = cstr(string);
    let mut caps = [usize::MAX; 2 * (MAX_GROUPS + 1)];
    let mut start = 0usize;
    while start <= text.len() {
        for v in caps.iter_mut() {
            *v = usize::MAX;
        }
        if c.run(c.entry, start, text, &mut caps, eflags, 0) {
            if !pmatch.is_null() {
                let n = nmatch.min(MAX_GROUPS + 1);
                for i in 0..n {
                    let so = caps[i * 2];
                    let eo = caps[i * 2 + 1];
                    let slot = &mut *pmatch.add(i);
                    if so == usize::MAX || eo == usize::MAX {
                        slot.rm_so = -1;
                        slot.rm_eo = -1;
                    } else {
                        slot.rm_so = so as i64;
                        slot.rm_eo = eo as i64;
                    }
                }
            }
            return 0;
        }
        start += 1;
    }
    REG_NOMATCH
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn regerror(
    errcode: i32,
    _preg: *const RegexT,
    errbuf: *mut u8,
    errbuf_size: usize,
) -> usize {
    let msg: &[u8] = match errcode {
        0 => b"No error",
        REG_NOMATCH => b"No match",
        REG_BADPAT => b"Invalid regular expression",
        REG_ECTYPE => b"Invalid character class",
        5 => b"Trailing backslash",
        7 => b"Unmatched [ or [^",
        REG_EPAREN => b"Unmatched ( or \\(",
        REG_EBRACE => b"Unmatched \\{",
        REG_BADBR => b"Invalid content of \\{\\}",
        REG_ERANGE => b"Invalid range end",
        REG_ESPACE => b"Out of memory",
        REG_BADRPT => b"Invalid preceding regular expression",
        _ => b"Unknown regex error",
    };
    let need = msg.len() + 1;
    if !errbuf.is_null() && errbuf_size > 0 {
        let n = need.min(errbuf_size);
        core::ptr::copy_nonoverlapping(msg.as_ptr(), errbuf, n - 1);
        *errbuf.add(n - 1) = 0;
    }
    need
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn regfree(preg: *mut RegexT) {
    if preg.is_null() {
        return;
    }
    if !(*preg).opaque.is_null() {
        free((*preg).opaque);
        (*preg).opaque = core::ptr::null_mut();
    }
    (*preg).re_nsub = 0;
}

// Заглушки для неиспользуемых констант, чтобы не было предупреждений.
const _: i32 = REG_NOSUB;
const _: Node = NODE_ZERO;
const _: Inst = INST_ZERO;
