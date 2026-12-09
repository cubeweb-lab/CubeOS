// src/cube_core/vesa_log.rs — вывод логов в framebuffer
mod font;

/// Состояние парсера ANSI Escape-последовательностей для консольного вывода
/// Редактировал: CubeDev
#[derive(Copy, Clone, PartialEq)]
enum AnsiState {
    Normal,
    Esc,
    Csi,
}

const ANSI_MAX_PARAMS: usize = 8;

pub struct VesaLogger {
    fb: *mut u32,
    width: usize,
    height: usize,
    pitch: usize,
    x: usize,
    y: usize,
    fg: u32,
    bg: u32,
    // Состояние ANSI-парсера (ESC [ ... <cmd>)
    // Редактировал: CubeDev
    ansi_state: AnsiState,
    ansi_params: [u16; ANSI_MAX_PARAMS],
    ansi_param_count: usize,
    ansi_cur_val: u16,
    ansi_has_digit: bool,
    ansi_bold: bool,
}

impl VesaLogger {
    pub fn new(fb_addr: u64, width: u32, height: u32, pitch: u32) -> Self {
        Self {
            fb: crate::memory::phys_to_virt(fb_addr) as *mut u32,
            width: width as usize,
            height: height as usize,
            pitch: pitch as usize,
            x: 0,
            y: 0,
            fg: 0x00FFFFFF, // белый
            bg: 0x00000000, // чёрный
            ansi_state: AnsiState::Normal,
            ansi_params: [0; ANSI_MAX_PARAMS],
            ansi_param_count: 0,
            ansi_cur_val: 0,
            ansi_has_digit: false,
            ansi_bold: false,
        }
    }

    fn put_pixel(&mut self, x: usize, y: usize, color: u32) {
        if x < self.width && y < self.height {
            unsafe {
                let offset = y * (self.pitch / 4) + x;
                *self.fb.add(offset) = color;
            }
        }
    }

    fn draw_char(&mut self, x: usize, y: usize, ch: u8) {
        if ch < 0x20 || ch > 0x7E { return; }
        let char_index = (ch as usize) - 0x20;
        let base = char_index * font::FONT_HEIGHT;

        for row in 0..font::FONT_HEIGHT {
            let byte = font::FONT[base + row];
            for col in 0..font::FONT_WIDTH {
                let pixel_x = x + col;
                let pixel_y = y + row;
                if byte & (1 << (7 - col)) != 0 {
                    self.put_pixel(pixel_x, pixel_y, self.fg);
                } else {
                    self.put_pixel(pixel_x, pixel_y, self.bg);
                }
            }
        }
    }

    pub fn write_string(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }

    /// Возвращает RGB-цвет из стандартной 16-цветной палитры ANSI
    /// Редактировал: CubeDev
    fn ansi_color(idx: u16, bright: bool) -> u32 {
        const NORMAL: [u32; 8] = [
            0x00000000, // 0: Black
            0x00AA0000, // 1: Red
            0x0000AA00, // 2: Green
            0x00AA5500, // 3: Yellow/Brown
            0x000000AA, // 4: Blue
            0x00AA00AA, // 5: Magenta
            0x0000AAAA, // 6: Cyan
            0x00AAAAAA, // 7: White
        ];
        const BRIGHT: [u32; 8] = [
            0x00555555, // 0: Bright Black
            0x00FF5555, // 1: Bright Red
            0x0055FF55, // 2: Bright Green
            0x00FFFF55, // 3: Bright Yellow
            0x005555FF, // 4: Bright Blue
            0x00FF55FF, // 5: Bright Magenta
            0x0055FFFF, // 6: Bright Cyan
            0x00FFFFFF, // 7: Bright White
        ];
        let i = (idx as usize) & 7;
        if bright { BRIGHT[i] } else { NORMAL[i] }
    }


    /// Очищает прямоугольную область экрана фоновым цветом
    /// Редактировал: CubeDev
    fn fill_bg_rect(&mut self, x0: usize, y0: usize, w: usize, h: usize) {
        let x1 = (x0 + w).min(self.width);
        let y1 = (y0 + h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                self.put_pixel(px, py, self.bg);
            }
        }
    }


    /// Выполняет разобранную ANSI CSI-команду (`ESC [ params cmd`)
    /// Редактировал: CubeDev
    fn handle_csi(&mut self, cmd: u8) {
        let count = self.ansi_param_count;
        let p0 = if count > 0 { self.ansi_params[0] } else { 0 };
        let p1 = if count > 1 { self.ansi_params[1] } else { 0 };

        match cmd {
            b'm' => {
                // SGR: цвета текста/фона и сброс атрибутов
                if count == 0 {
                    self.fg = 0x00FFFFFF;
                    self.bg = 0x00000000;
                    self.ansi_bold = false;
                    return;
                }
                for i in 0..count {
                    match self.ansi_params[i] {
                        0 => {
                            self.fg = 0x00FFFFFF;
                            self.bg = 0x00000000;
                            self.ansi_bold = false;
                        }
                        1 => self.ansi_bold = true,
                        22 => self.ansi_bold = false,
                        30..=37 => self.fg = Self::ansi_color(self.ansi_params[i] - 30, self.ansi_bold),
                        39 => self.fg = 0x00FFFFFF,
                        40..=47 => self.bg = Self::ansi_color(self.ansi_params[i] - 40, false),
                        49 => self.bg = 0x00000000,
                        90..=97 => self.fg = Self::ansi_color(self.ansi_params[i] - 90, true),
                        100..=107 => self.bg = Self::ansi_color(self.ansi_params[i] - 100, true),
                        _ => {}
                    }
                }
            }
            b'J' => {
                // Очистка экрана (2J = весь экран, 0J = от курсора до конца)
                if p0 == 2 || p0 == 3 {
                    self.clear();
                } else if p0 == 0 {
                    self.fill_bg_rect(self.x, self.y, self.width - self.x, font::FONT_HEIGHT);
                    if self.y + font::FONT_HEIGHT < self.height {
                        self.fill_bg_rect(0, self.y + font::FONT_HEIGHT, self.width, self.height - self.y - font::FONT_HEIGHT);
                    }
                }
            }
            b'K' => {
                // Очистка текущей строки (0K = до конца строки, 2K = вся строка)
                if p0 == 2 {
                    self.fill_bg_rect(0, self.y, self.width, font::FONT_HEIGHT);
                } else if p0 == 0 {
                    self.fill_bg_rect(self.x, self.y, self.width - self.x, font::FONT_HEIGHT);
                }
            }
            b'H' | b'f' => {
                // Позиционирование курсора (1-based row;col)
                let row = p0.saturating_sub(1) as usize;
                let col = p1.saturating_sub(1) as usize;
                let max_cols = (self.width / font::FONT_WIDTH).saturating_sub(1);
                let max_rows = (self.height / font::FONT_HEIGHT).saturating_sub(1);
                self.x = col.min(max_cols) * font::FONT_WIDTH;
                self.y = row.min(max_rows) * font::FONT_HEIGHT;
            }
            b'A' => {
                let n = p0.max(1) as usize * font::FONT_HEIGHT;
                self.y = self.y.saturating_sub(n);
            }
            b'B' => {
                let n = p0.max(1) as usize * font::FONT_HEIGHT;
                let max_y = (self.height / font::FONT_HEIGHT).saturating_sub(1) * font::FONT_HEIGHT;
                self.y = (self.y + n).min(max_y);
            }
            b'C' => {
                let n = p0.max(1) as usize * font::FONT_WIDTH;
                let max_x = (self.width / font::FONT_WIDTH).saturating_sub(1) * font::FONT_WIDTH;
                self.x = (self.x + n).min(max_x);
            }
            b'D' => {
                let n = p0.max(1) as usize * font::FONT_WIDTH;
                self.x = self.x.saturating_sub(n);
            }
            b'G' => {
                let col = p0.saturating_sub(1) as usize;
                let max_cols = (self.width / font::FONT_WIDTH).saturating_sub(1);
                self.x = col.min(max_cols) * font::FONT_WIDTH;
            }
            _ => {}
        }
    }


    pub fn write_byte(&mut self, byte: u8) {
        // Обработка состояний ANSI Escape-последовательностей
        // Редактировал: CubeDev
        match self.ansi_state {
            AnsiState::Esc => {
                if byte == b'[' {
                    self.ansi_state = AnsiState::Csi;
                    self.ansi_param_count = 0;
                    self.ansi_cur_val = 0;
                    self.ansi_has_digit = false;
                } else {
                    self.ansi_state = AnsiState::Normal;
                }
                return;
            }
            AnsiState::Csi => {
                if byte >= b'0' && byte <= b'9' {
                    self.ansi_cur_val = self.ansi_cur_val.saturating_mul(10).saturating_add((byte - b'0') as u16);
                    self.ansi_has_digit = true;
                    return;
                }
                if byte == b';' {
                    if self.ansi_param_count < ANSI_MAX_PARAMS {
                        self.ansi_params[self.ansi_param_count] = self.ansi_cur_val;
                        self.ansi_param_count += 1;
                    }
                    self.ansi_cur_val = 0;
                    self.ansi_has_digit = false;
                    return;
                }
                if byte == b'?' {
                    return;
                }
                if byte >= 0x40 && byte <= 0x7E {
                    if (self.ansi_has_digit || self.ansi_param_count > 0) && self.ansi_param_count < ANSI_MAX_PARAMS {
                        self.ansi_params[self.ansi_param_count] = self.ansi_cur_val;
                        self.ansi_param_count += 1;
                    }
                    self.ansi_state = AnsiState::Normal;
                    self.handle_csi(byte);
                    return;
                }
                self.ansi_state = AnsiState::Normal;
                return;
            }
            AnsiState::Normal => {}
        }

        if byte == 0x1B {
            self.ansi_state = AnsiState::Esc;
            return;
        }

        match byte {
            b'\n' => {
                self.x = 0;
                self.y += font::FONT_HEIGHT;
            }
            b'\r' => {
                self.x = 0;
            }
            b'\t' => {
                let col = self.x / font::FONT_WIDTH;
                let next_col = (col + 4) & !3;
                self.x = next_col * font::FONT_WIDTH;
            }
            // Backspace erases the previous cell; the cursor moves back without wrapping
            b'\x08' => {
                if self.x >= font::FONT_WIDTH {
                    self.x -= font::FONT_WIDTH;
                    self.draw_char(self.x, self.y, b' ');
                }
                return;
            }
            _ => {
                self.draw_char(self.x, self.y, byte);
                self.x += font::FONT_WIDTH;
            }
        }

        // Перенос строки
        if self.x + font::FONT_WIDTH > self.width {
            self.x = 0;
            self.y += font::FONT_HEIGHT;
        }

        // Скроллинг
        if self.y + font::FONT_HEIGHT > self.height {
            self.scroll();
        }
    }

    pub fn clear(&mut self) {
        for y in 0..self.height {
            for x in 0..self.width {
                self.put_pixel(x, y, self.bg);
            }
        }
        self.x = 0;
        self.y = 0;
    }

    fn scroll(&mut self) {
        let line_height = font::FONT_HEIGHT;
        let line_bytes = self.pitch * line_height;

        unsafe {
            core::ptr::copy(
                self.fb.add(line_height * (self.pitch / 4)),
                            self.fb,
                            (self.height - line_height) * (self.pitch / 4),
            );

            // Очищаем последнюю строку
            let last_line = (self.height - line_height) * (self.pitch / 4);
            for i in 0..(self.width * line_height) {
                *self.fb.add(last_line + i) = self.bg;
            }
        }

        self.y -= line_height;
    }

    pub fn log(&mut self, level: &str, msg: &str) {
        let color = match level {
            "OK" => 0x0000FF00,    // зелёный
            "INFO" => 0x00FFFFFF,  // белый
            "WARN" => 0x00FFFF00,  // жёлтый
            "ERROR" => 0x00FF0000, // красный
            _ => 0x00FFFFFF,
        };

        self.fg = color;
        self.write_string("[");
        self.write_string(level);
        self.write_string("] ");
        self.fg = 0x00FFFFFF;
        self.write_string(msg);
        self.write_string("\n");
    }
}

// Global console shared by kernel boot logs and user-space stdout.
static mut CONSOLE: Option<VesaLogger> = None;

pub fn console_init(fb_addr: u64, width: u32, height: u32, pitch: u32) {
    unsafe {
        CONSOLE = Some(VesaLogger::new(fb_addr, width, height, pitch));
    }
}

pub fn console_reset() {
    unsafe {
        if let Some(ref mut console) = CONSOLE {
            console.clear();
        }
    }
}

pub fn console_write_string(s: &str) {
    unsafe {
        if let Some(ref mut console) = CONSOLE {
            console.write_string(s);
        }
    }
}

pub fn console_log(level: &str, msg: &str) {
    unsafe {
        if let Some(ref mut console) = CONSOLE {
            console.log(level, msg);
        }
    }
}

pub extern "C" fn console_putc(byte: u8) {
    unsafe {
        if let Some(ref mut console) = CONSOLE {
            console.write_byte(byte);
        }
    }
}

pub extern "C" fn console_clear() {
    console_reset();
}
