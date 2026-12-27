use crate::{channel::Channel, config::*, paint::*, platform::*, view::Act::*, view::*};
const TABS: [(&str, u32); 10] = [
    ("Оформление", 0xe790),
    ("Док", 0xe7f4),
    ("Шторка", 0xe713),
    ("Часы", 0xe823),
    ("Пуск", 0xe71d),
    ("Анимации", 0xe916),
    ("Профили", 0xe8f1),
    ("Обновления", 0xe895),
    ("Островок", 0xe8bd),
    ("Проводник", 0xe8b7),
];
const X: i32 = 260;
pub const SAMPLES: [C; 8] = [
    0xffabe0ff, 0xffa6ceff, 0xffd8bcfc, 0xfff8bbd6, 0xffffcaad, 0xffffe28a, 0xffb9ebb2, 0xff8fe8dd,
];
fn head(f: &mut Frame, t: Palette, y: &mut i32, title: &str) {
    f.c.text(title, X + 10, *y + 14, 608, 21, 13, t.ac, 1, 0);
    *y += 44;
}
fn row(f: &mut Frame, t: Palette, y: &mut i32, title: &str, desc: &str, width: i32) -> i32 {
    let h = if desc.is_empty() { 61 } else { 74 };
    let mid = *y + h / 2;
    f.c.card(X, *y, 654, h, 18, t.bg);
    f.c.text(
        title,
        X + 19,
        mid - 12 - if desc.is_empty() { 0 } else { 10 },
        610 - width,
        24,
        15,
        t.text,
        1,
        0,
    );
    if !desc.is_empty() {
        f.c.text(desc, X + 19, mid + 1, 610 - width, 20, 13, t.faint, 0, 0);
    }
    *y += h + 5;
    mid
}
fn cmd(f: &mut Frame, t: Palette, y: &mut i32, title: &str, desc: &str, label: &str, a: Act) {
    let w = (label.chars().count() as i32 * 8 + 32).max(136);
    let mid = row(f, t, y, title, desc, w);
    f.btn(
        X + 637 - w,
        mid - 18,
        w,
        37,
        19,
        mix(t.bg, t.ac, 0.21),
        t.ac,
        label,
        14,
        a,
    );
}
impl Ui {
    fn switch(
        &self,
        f: &mut Frame,
        t: Palette,
        y: &mut i32,
        key: &'static str,
        label: &str,
        desc: &str,
    ) {
        let mid = row(f, t, y, label, desc, 52);
        let x = X + 585;
        let on = if key == "Login" {
            self.login
        } else if key == "Auto" {
            self.channel.auto
        } else {
            self.cfg.on(key)
        };
        let pct = self
            .active_switch
            .filter(|v| v.0 == key)
            .map_or(1., |(_, at)| {
                1. - (1. - ((time() - at) as f32 / 130.).clamp(0., 1.)).powi(3)
            });
        let pc = if on { pct } else { 1. - pct };
        f.c.card(x, mid - 15, 52, 30, 15, mix(t.dim, t.ac, pc));
        f.c.card(
            x + 4 + sc(22, pc),
            mid - 11,
            22,
            22,
            11,
            mix(t.text, t.ink, pc),
        );
        f.hit(
            x - 6,
            mid - 20,
            64,
            40,
            if key == "Login" {
                Login
            } else if key == "Auto" {
                Auto
            } else {
                Toggle(key)
            },
        );
    }
    pub fn options(&self) -> Frame {
        let p = &self.cfg;
        let t = Palette::new(p);
        let a = self.area();
        let room = a.b - self.top();
        let k = self
            .dpi
            .min((a.w() - 28) as f32 / 954.)
            .min((room - 78) as f32 / 680.)
            .max(0.25);
        let (x, y) = self.opts_pos.unwrap_or((
            a.l + (a.w() - sc(954, k)) / 2,
            self.top() + (room - sc(680, k) - 74) / 2,
        ));
        let mut f = Frame::new(
            x.clamp(a.l, (a.r - sc(954, k)).max(a.l)),
            y.clamp(a.t, (a.b - sc(680, k)).max(a.t)),
            954,
            680,
            k,
        );
        f.c.card(0, 0, 954, 680, 12, t.bg);
        f.hit(0, 0, 954, 68, Move);
        f.c.logo(39, 35, 33, t);
        f.c.text(
            &format!("Pixel Launcher  {VERSION}"),
            68,
            15,
            400,
            40,
            19,
            t.text,
            1,
            0,
        );
        f.c.card(665, 16, 166, 36, 18, t.mid);
        f.c.glyph(0xe70d, 690, 34, 14, t.ac);
        f.c.text("Открыть шторку", 707, 16, 120, 36, 13, t.ac, 1, 0);
        f.hit(665, 16, 166, 36, Shade);
        f.sym(854, 15, 36, 0, t.faint, 0xe921, 14, Min);
        f.sym(900, 15, 36, 0, t.text, 0xe8bb, 15, Close);
        for (i, (name, g)) in TABS.iter().enumerate() {
            let y = 80 + i as i32 * 50;
            let on = self.section == i;
            let fg = if on { t.ink } else { t.text };
            if on || self.hover == Section(i) {
                f.c.card(15, y, 211, 47, 25, if on { t.ac } else { t.mid });
            }
            f.c.glyph(*g, 40, y + 24, 19, fg);
            f.c.text(name, 70, y, 153, 49, 15, fg, 1, 0);
            f.hit(15, y, 211, 49, Section(i));
        }
        f.c.glyph(0xe73e, 37, 599, 15, t.ac);
        f.c.text("Автосохранение", 52, 584, 160, 30, 13, t.faint, 0, 0);
        f.btn(28, 619, 183, 42, 21, t.ac, t.ink, "Готово", 15, Close);
        f.c.card(240, 72, 694, 588, 29, t.mid);
        f.c.text(TABS[self.section].0, 264, 84, 570, 46, 28, t.text, 1, 0);
        f.sym(871, 90, 38, 0, t.faint, 0xe7a7, 17, Revert);
        let saved = f.c.save();
        f.c.clip(244, 142, 680, 500);
        f.clip = Some(Rect {
            l: 244,
            t: 142,
            r: 924,
            b: 642,
        });
        let off = self.scroll[OPTIONS];
        let mut y = 142 - off;
        match self.section {
            8 => {
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Островок Pixel",
                    "Фокус, папки, заметки и календарь",
                    "Открыть",
                    Hub(0),
                );
            }
            9 => {
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Pixel Files",
                    "Встроенный проводник, отдельное окно",
                    "Открыть",
                    Files(0),
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Открытие папок в Windows",
                    "Обработчик папок и дисков, вкладки и горячие клавиши",
                    "Настроить",
                    Files(2),
                );
                let pin = p.pins.iter().any(|k| k == crate::suite::FILES);
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Pixel Files в доке",
                    "Позицию можно изменить перетаскиванием",
                    if pin {
                        "Открепить"
                    } else {
                        "Закрепить"
                    },
                    Pin(crate::suite::FILES.into(), 0),
                );
            }
            0 => {
                f.c.card(X, y, 654, 113, 18, t.bg);
                f.c.text("Акцентный цвет", X + 19, y + 10, 350, 26, 15, t.text, 1, 0);
                for (i, &color) in SAMPLES.iter().enumerate() {
                    let x = X + 19 + i as i32 * 56;
                    f.c.card(x, y + 49, 42, 42, 21, color);
                    if color == p.accent {
                        f.c.glyph(0xe73e, x + 21, y + 70, 18, 0xff152436);
                    }
                    f.hit(x, y + 49, 42, 42, Accent(color));
                }
                f.c.card(X + 475, y + 50, 114, 40, 19, t.mid);
                f.c.text(
                    &format!("{}{}", self.hex, if self.field == 1 { "│" } else { "" }),
                    X + 490,
                    y + 50,
                    95,
                    40,
                    14,
                    t.text,
                    0,
                    0,
                );
                f.hit(X + 475, y + 50, 114, 40, Field(1));
                f.sym(X + 598, y + 50, 39, t.ac, t.ink, 0xe73e, 16, Apply);
                y += 118;
            }
            1 => {
                self.switch(
                    &mut f,
                    t,
                    &mut y,
                    "Login",
                    "Запускать вместе с Windows",
                    "Открывать док при входе без окна настроек",
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Только док Pixel",
                    if self.tray {
                        "Панель Windows скрыта до выхода из лаунчера"
                    } else {
                        "Панель задач Windows видна"
                    },
                    if self.tray {
                        "Вернуть панель"
                    } else {
                        "Скрыть панель"
                    },
                    Tray,
                );
            }
            _ => {}
        }
        for &(section, key, label, desc, unit, step) in ROWS {
            if p.p("IslandPosition") != 2 && matches!(key, "IslandX" | "IslandHide" | "IslandW")
                || p.p("IslandPosition") == 2 && key == "ChipWidth"
            {
                continue;
            }
            if section != self.section || !p.on("HideBar") && key.starts_with("Edge") {
                continue;
            }
            if key.is_empty() {
                head(&mut f, t, &mut y, label);
                continue;
            }
            if unit == "toggle" {
                self.switch(&mut f, t, &mut y, key, label, desc);
                continue;
            }
            let val = p.p(key);
            if unit.contains('|') {
                let mid = row(&mut f, t, &mut y, label, "", 320);
                let mut x = X + 637;
                for (j, s) in unit
                    .split('|')
                    .enumerate()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                {
                    let w = 78.max(22 + 8 * s.chars().count() as i32);
                    x -= w;
                    let on = j as i32 == val;
                    f.btn(
                        x,
                        mid - 18,
                        w,
                        36,
                        18,
                        if on { t.ac } else { t.mid },
                        if on { t.ink } else { t.text },
                        s,
                        13,
                        Set(key, j as i32),
                    );
                    x -= 3;
                }
            } else {
                let mid = row(&mut f, t, &mut y, label, "", 332);
                let x = X + 309;
                let &(_, _, lo, hi) = BOUNDS.iter().find(|b| b.0 == key).unwrap();
                let value = (val - lo) * 244 / (hi - lo);
                f.c.card(x, mid - 6, 244, 12, 6, mix(t.bg, t.ac, 0.21));
                f.c.card(x, mid - 6, value - 5, 12, 6, t.ac);
                f.c.card(x + value - 3, mid - 15, 6, 29, 3, t.ac);
                f.c.text(
                    &format!("{val}{unit}"),
                    X + 561,
                    mid - 15,
                    76,
                    30,
                    14,
                    t.text,
                    1,
                    2,
                );
                f.hit(x - 4, mid - 20, 252, 40, Range(key, step));
            }
        }
        match self.section {
            0 => {
                for (i, (_, m)) in self.screens.iter().enumerate() {
                    cmd(
                        &mut f,
                        t,
                        &mut y,
                        &format!("Монитор {}", i + 1),
                        &format!("{} × {}", m.bounds.w(), m.bounds.h()),
                        if m.name() == self.screen.name() {
                            "Выбран"
                        } else {
                            "Выбрать"
                        },
                        Display(i),
                    );
                }
            }
            1 => {
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Добавить в док",
                    "Программы закрепляются правой кнопкой в «Пуске»",
                    "Выбрать папку",
                    Folder,
                );
                for id in &p.pins {
                    let mid = row(
                        &mut f,
                        t,
                        &mut y,
                        self.apps.entries.get(id).map_or(id.as_str(), |e| &e.name),
                        "",
                        180,
                    );
                    for (n, icon) in [0xe70e, 0xe70d, 0xe77a].iter().enumerate() {
                        f.sym(
                            745 + n as i32 * 47,
                            mid - 18,
                            36,
                            t.mid,
                            t.ac,
                            *icon,
                            16,
                            Pin(id.clone(), [-1, 1, 0][n]),
                        );
                    }
                }
            }
            2 => {
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Стандартный размер",
                    "390 × 555  ·  Цвета, плитки и закрепления сохранятся",
                    "Вернуть размер",
                    Standard,
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Быстрые настройки",
                    "Перенос и изменение размера плиток мышью",
                    "Изменить плитки",
                    Edit,
                );
            }
            4 => cmd(
                &mut f,
                t,
                &mut y,
                "Меню «Пуск»",
                &format!("{} приложений из Windows", self.apps.catalog.len()),
                "Открыть сетку",
                Start,
            ),
            5 => cmd(
                &mut f,
                t,
                &mut y,
                "Проверить движение",
                "Esc закрывает панель",
                "Открыть шторку",
                Shade,
            ),
            6 => {
                if crate::update::profile().join("Pixel.4.backup").is_file() {
                    cmd(
                        &mut f,
                        t,
                        &mut y,
                        "Переносная версия 4.0",
                        "Оформление и закрепления из папки лаунчера",
                        "Применить",
                        OldProfile(true),
                    );
                    cmd(
                        &mut f,
                        t,
                        &mut y,
                        "Последний профиль",
                        "Оформление и закрепления до установки 5.0",
                        "Применить",
                        OldProfile(false),
                    );
                }
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "По умолчанию",
                    "Сиреневый акцент, скрытый верх и ваша сетка плиток",
                    "Применить",
                    Preset(0),
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Компактный",
                    "Небольшие значки, часы и узкая шторка",
                    "Применить",
                    Preset(1),
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Светлый",
                    "Светлая тема с голубым акцентом",
                    "Применить",
                    Preset(2),
                );
                head(&mut f, t, &mut y, "Перенос настроек");
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Сохранить профиль",
                    "Оформление и плитки без путей к программам",
                    "Экспорт",
                    File(true),
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Загрузить профиль",
                    "Применить ранее сохранённый файл .pixel",
                    "Импорт",
                    File(false),
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Отменить изменения",
                    "Вернуть оформление на момент открытия настроек",
                    "Вернуть",
                    Revert,
                );
                cmd(
                    &mut f,
                    t,
                    &mut y,
                    "Сбросить оформление",
                    "Закреплённые приложения останутся на месте",
                    "Сбросить",
                    Preset(0),
                );
            }
            7 => {
                f.c.card(X, y, 654, 105, 25, t.bg);
                f.c.logo(X + 44, y + 52, 46, t);
                f.c.text(
                    &format!("Pixel Launcher  {VERSION}"),
                    X + 84,
                    y + 18,
                    368,
                    32,
                    20,
                    t.text,
                    1,
                    0,
                );
                f.c.text(
                    &self.channel.status,
                    X + 85,
                    y + 50,
                    376,
                    25,
                    13,
                    t.faint,
                    0,
                    0,
                );
                let label = if self.channel.busy.is_some() {
                    "Проверяем…"
                } else if Channel::pending() {
                    "Отменить"
                } else if self.channel.loaded.is_some() {
                    "Установить позже"
                } else {
                    "Проверить"
                };
                f.btn(X + 475, y + 31, 160, 42, 21, t.ac, t.ink, label, 14, Update);
                y += 110;
                head(&mut f, t, &mut y, "Установка");
                self.switch(
                    &mut f,
                    t,
                    &mut y,
                    "Auto",
                    "Автообновление",
                    "Раз в сутки при работе лаунчера. Установка при следующем запуске.",
                );
                head(&mut f, t, &mut y, "Источник обновлений");
                f.c.card(X, y, 654, 118, 18, t.bg);
                f.c.text(
                    "GitHub   ·   владелец/репозиторий",
                    X + 19,
                    y + 13,
                    490,
                    28,
                    15,
                    t.text,
                    1,
                    0,
                );
                f.c.card(X + 18, y + 50, 440, 42, 21, t.mid);
                f.c.text(
                    &format!("{}{}", self.repo, if self.field == 2 { "│" } else { "" }),
                    X + 33,
                    y + 50,
                    415,
                    42,
                    14,
                    t.text,
                    0,
                    0,
                );
                f.hit(X + 18, y + 50, 440, 42, Field(2));
                f.btn(
                    X + 490,
                    y + 53,
                    145,
                    37,
                    19,
                    mix(t.bg, t.ac, 0.21),
                    t.ac,
                    "Сохранить",
                    14,
                    Apply,
                );
                y += 135;
                f.c.glyph(0xe72e, X + 18, y + 10, 16, t.ac);
                f.c.text(
                    "Устанавливаются только версии с проверенной подписью издателя.",
                    X + 35,
                    y - 2,
                    590,
                    24,
                    13,
                    t.faint,
                    0,
                    0,
                );
                y += 28;
            }
            _ => {}
        }
        f.c.restore(saved);
        f.clip = Option::None;
        let content = y + off - 142 + 12;
        f.scroll = (content - 500).max(0);
        if f.scroll > 0 {
            let h = 32.max(250000 / content);
            f.c.card(923, 147 + (490 - h) * off / f.scroll, 4, h, 2, t.dim);
        }
        f
    }
}
