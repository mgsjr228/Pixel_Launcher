use crate::{paint::*, platform::*, view::Act::*, view::*};
impl Ui {
    pub fn menu(&mut self) -> Frame {
        let t = Palette::new(&self.cfg);
        let w = self.area();
        let id = self.menu_id.clone();
        let mut rows = Vec::<(u32, String, Act)>::new();
        let mut add = |i, s: &str, a| rows.push((i, s.into(), a));
        let mut label = "Pixel Desktop".to_string();
        if id == "@active" {
            if let Some(e) = self
                .apps
                .entries
                .values()
                .find(|e| e.windows.iter().any(|v| v.h == self.apps.fg))
            {
                label = e.name.clone();
                if let Some(w) = e.windows.iter().find(|w| w.h == self.apps.fg) {
                    if self.cfg.on("WinControls") {
                        add(0xe8a9, "Разместить окно", Manage(w.h, w.pid));
                    }
                    add(0xe921, "Свернуть", Win(w.h, w.pid, 2));
                    add(0xe8bb, "Закрыть окно", Win(w.h, w.pid, 5));
                }
                if e.windows.len() > 1 {
                    add(0xe8a7, "Окна приложения", Group(e.id.clone()));
                }
            }
            add(0xe8b7, "Открыть Pixel Files", Files(0));
            add(0xe713, "Настройки Pixel", Options);
        } else if id == "@power" {
            label = "Система".into();
            add(0xe7e8, "Параметры питания", Uri("powersleep"));
            if self.tray {
                add(0xe74b, "Вернуть панель Windows", Tray);
            }
            add(0xe711, "Выйти из Pixel Desktop", Exit);
        } else if let Some(e) = self.apps.entries.get(&id) {
            label = e.name.clone();
            if id == crate::suite::FILES {
                add(0xe78b, "Новое окно", Files(1));
                add(0xe896, "Загрузки", Files(3));
                add(0xe713, "Настройки файлов", Files(2));
            }
            if e.windows.len() > 1 {
                add(0xe8a7, "Выбрать окно", Group(id.clone()));
            } else if let Some(a) = e.windows.first() {
                add(
                    0xe8a7,
                    if iconic(a.h) {
                        "Восстановить"
                    } else {
                        "Перейти к окну"
                    },
                    Win(a.h, a.pid, 4),
                );
            }
            if self.cfg.on("WinControls") {
                if let Some(w) = e
                    .windows
                    .iter()
                    .find(|w| w.h == self.apps.fg)
                    .or_else(|| e.windows.first())
                {
                    add(0xe8a9, "Разместить окно", Manage(w.h, w.pid));
                }
            }
            if e.target.to_lowercase().ends_with(".exe")
                && std::path::Path::new(&e.target).is_absolute()
            {
                add(
                    0xe8b7,
                    "Расположение файла",
                    Reveal(e.target.clone().into()),
                );
            }
            if !e.launch.is_empty() {
                add(
                    0xe8e5,
                    if e.windows.is_empty() {
                        "Открыть"
                    } else {
                        "Запустить ещё раз"
                    },
                    Launch(id.clone()),
                );
                let pin = self.cfg.pins.contains(&id);
                add(
                    if pin { 0xe77a } else { 0xe718 },
                    if pin {
                        "Открепить"
                    } else {
                        "Закрепить"
                    },
                    Pin(id.clone(), 0),
                );
            }
            add(0, "", None);
            if e.windows.len() > 1 {
                add(0xe711, "Закрыть окно…", Group(format!("!{id}")));
            } else {
                add(
                    0xe711,
                    "Закрыть",
                    e.windows
                        .first()
                        .map(|a| Win(a.h, a.pid, 5))
                        .unwrap_or(None),
                );
            }
        } else {
            add(0xe713, "Настройки Pixel Desktop", Options);
            add(0xe770, "Показать рабочий стол", ShowDesk);
            add(0xe71d, "Приложения", Start);
            add(0xe8bd, "Островок Pixel", Hub(0));
            add(0xe8b7, "Pixel Files", Files(0));
            add(0xe9e9, "Быстрые настройки", Shade);
            add(0, "", None);
            add(0xe8b7, "Закрепить папку…", Folder);
            add(
                0xe823,
                if self.cfg.on("Clock") {
                    "Скрыть часы"
                } else {
                    "Показать часы"
                },
                Toggle("Clock"),
            );
            add(0xe770, "Параметры Windows", Uri(""));
            if self.tray {
                add(0xe74b, "Вернуть панель Windows", Tray);
            }
            add(0, "", None);
            add(0xe7e8, "Выйти из Pixel Desktop", Exit);
        }
        let height = 91
            + rows
                .iter()
                .map(|v| if v.0 == 0 { 11 } else { 40 })
                .sum::<i32>();
        let k = self
            .zoom()
            .min(1.25 * self.dpi)
            .min((w.h() - 12) as f32 / height as f32)
            .min(w.w() as f32 / 302.);
        let x = (self.at.x - sc(151, k)).clamp(w.l, (w.r - sc(302, k)).max(w.l));
        let y = if self.at.y - w.t > sc(height, k) {
            self.at.y - sc(height, k) + 6
        } else {
            (self.at.y - 6).min(w.b - sc(height, k))
        };
        let mut f = Frame::new(x, y, 302, height, k);
        if t.shadow {
            f.c.shadow(10, 8, 282, height - 18, 27);
        }
        f.c.card(
            10,
            8,
            282,
            height - 18,
            self.cfg.p("Corner").clamp(12, 27),
            t.bg,
        );
        if id.is_empty() {
            f.c.logo(43, 42, 34, t);
            f.c.text(VERSION, 223, 18, 58, 48, 12, t.faint, 0, 1);
        } else if id == "@power" {
            f.c.glyph(0xe7e8, 43, 42, 25, t.ac);
        } else {
            self.apps
                .bubble(&mut f.c, t, &id, 43, 42, 34, self.cfg.p("Style"));
        }
        f.c.text(
            &label,
            73,
            17,
            if id.is_empty() { 147 } else { 198 },
            51,
            15,
            t.text,
            1,
            0,
        );
        f.c.card(30, 72, 242, 1, 0, t.dim);
        let mut y = 80;
        for (icon, s, act) in rows {
            if icon == 0 {
                f.c.card(30, y + 5, 242, 1, 0, t.dim);
                y += 11;
                continue;
            }
            if self.hover == act && act != None {
                f.c.card(18, y, 266, 39, 18, t.chip);
            }
            let color = match act {
                None => t.dim,
                Exit | Win(_, _, 5) => {
                    if self.cfg.p("Theme") == 2 {
                        0xff9c324f
                    } else {
                        0xffffbac6
                    }
                }
                _ => t.text,
            };
            f.c.glyph(
                icon,
                41,
                y + 20,
                17,
                if color == t.text { t.ac } else { color },
            );
            f.c.text(&s, 65, y, 207, 39, 14, color, 0, 0);
            let suffix = match act {
                Start => "F3",
                Options => "F4",
                Shade => "F2",
                _ => "",
            };
            if !suffix.is_empty() {
                f.c.text(suffix, 239, y, 36, 39, 12, t.faint, 0, 1);
            }
            f.hit(18, y, 266, 39, act);
            y += 40;
        }
        f
    }
    pub fn choice(&mut self) -> Frame {
        let area = self.area();
        let t = Palette::new(&self.cfg);
        let k = self.scale().max(0.35);
        let count = (((area.w() as f32 / k) as i32 - 120) / 250).max(1) as usize;
        let mut wins = self
            .apps
            .entries
            .get(&self.group)
            .map(|e| e.windows.clone())
            .unwrap_or_default();
        wins.sort_by_key(|w| w.h);
        let width = wins.len().min(count).max(1) as i32 * 250 + 30;
        let mut f = Frame::new(
            area.l + (area.w() - sc(width, k)) / 2,
            self.dock_dims().5 - sc(232, k) - 1,
            width,
            232,
            k,
        );
        f.c.card(0, 0, width, 232, 20, t.bg);
        let title = self
            .apps
            .entries
            .get(&self.group)
            .map(|e| e.name.as_str())
            .unwrap_or_default();
        f.c.text(
            &format!(
                "{}   ·   {}",
                if self.close_group {
                    "Закрыть окно"
                } else {
                    title
                },
                wins.len()
            ),
            22,
            10,
            width - 108,
            30,
            16,
            t.text,
            1,
            0,
        );
        if wins.len() > count {
            f.sym(width - 85, 9, 32, t.tile, t.text, 0xe76c, 14, Page(1));
        }
        f.sym(width - 44, 9, 32, 0, t.text, 0xe711, 14, Close);
        let start = (self.scroll[CHOICE] as usize % wins.len().div_ceil(count).max(1)) * count;
        for (i, a) in wins.iter().skip(start).take(count).enumerate() {
            let x = 20 + i as i32 * 250;
            f.c.card(x, 51, 240, 164, 16, t.tile);
            self.apps.bubble(
                &mut f.c,
                t,
                &self.group,
                x + 120,
                116,
                40,
                self.cfg.p("Style"),
            );
            f.c.text(&a.title, x + 12, 181, 180, 28, 13, t.text, 0, 0);
            f.hit(
                x,
                51,
                240,
                164,
                Win(a.h, a.pid, if self.close_group { 5 } else { 4 }),
            );
            let mini = iconic(a.h);
            f.sym(
                x + 201,
                178,
                31,
                t.chip,
                t.text,
                if self.close_group {
                    0xe711
                } else if mini {
                    0xe923
                } else {
                    0xe921
                },
                13,
                Win(
                    a.h,
                    a.pid,
                    if self.close_group {
                        5
                    } else if mini {
                        4
                    } else {
                        2
                    },
                ),
            );
            if self.cfg.on("Live") {
                f.thumbs.push((
                    a.h,
                    Rect {
                        l: sc(x + 10, k),
                        t: sc(60, k),
                        r: sc(x + 230, k),
                        b: sc(172, k),
                    },
                ));
            }
        }
        f
    }
    pub fn tip(&self) -> Frame {
        let t = Palette::new(&self.cfg);
        let a = self.area();
        let k = self.dpi;
        let w = (self.tip.chars().count() as i32 * 8 + 32).clamp(70, 490);
        let x = if self.toast {
            a.l + a.w() / 2
        } else {
            self.tip_at.x
        };
        let y = if self.toast {
            self.dock_dims().5 - sc(54, k)
        } else {
            (self.tip_at.y - sc(55, k)).max(a.t)
        };
        let mut f = Frame::new(
            (x - sc(w / 2, k)).clamp(a.l, (a.r - sc(w, k)).max(a.l)),
            y,
            w,
            39,
            k,
        );
        f.c.card(1, 1, w - 2, 37, 18, t.bg);
        f.c.text(&self.tip, 10, 1, w - 20, 37, 14, t.text, 1, 1);
        f
    }
}
pub fn thumbnails(h: H, f: &Frame) -> Vec<H> {
    use windows::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Dwm::*,
    };
    let mut all = vec![];
    for &(src, r) in &f.thumbs {
        unsafe {
            if let Ok(th) = DwmRegisterThumbnail(HWND(h as _), HWND(src as _)) {
                all.push(th);
                if let Ok(sz) = DwmQueryThumbnailSourceSize(th) {
                    let k = (r.w() as f32 / sz.cx.max(1) as f32)
                        .min(r.h() as f32 / sz.cy.max(1) as f32);
                    let w = sc(sz.cx, k);
                    let ht = sc(sz.cy, k);
                    let x = r.l + (r.w() - w) / 2;
                    let y = r.t + (r.h() - ht) / 2;
                    let prop = DWM_THUMBNAIL_PROPERTIES {
                        dwFlags: 1 | 4 | 8,
                        rcDestination: RECT {
                            left: x,
                            top: y,
                            right: x + w,
                            bottom: y + ht,
                        },
                        opacity: 255,
                        fVisible: true.into(),
                        ..Default::default()
                    };
                    let _ = DwmUpdateThumbnailProperties(th, &prop);
                }
            }
        }
    }
    all
}
