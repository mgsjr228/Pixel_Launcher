use crate::{data::*, model::*, ops::*, win::*};
use std::{
    path::{Path, PathBuf},
    thread,
};
impl App {
    pub fn hit(&self, x: i32, y: i32) -> A {
        if self.modal.is_none()
            && self.popup.is_none()
            && self.geo.body.has(x, y)
            && self.geo.thumb.w() > 0
            && self.geo.thumb.pad(5).has(x, y)
        {
            return A::Scroll;
        }
        self.hits
            .iter()
            .rev()
            .find(|b| b.r.has(x, y))
            .map(|b| b.a.clone())
            .unwrap_or_default()
    }
    pub fn is_caption(&self, x: i32, y: i32) -> bool {
        self.modal.is_none()
            && self.popup.is_none()
            && matches!(
                self.hit((x as f32 / self.k) as i32, (y as f32 / self.k) as i32),
                A::None
            )
    }
    pub fn editing(&self) -> bool {
        matches!(self.focus, Focus::Path | Focus::Search | Focus::Field)
    }
    fn search_changed(&mut self) {
        if self.focus == Focus::Search {
            self.cur().query = self.edit.text.clone();
            self.cur().scroll = 0;
            self.filter();
        }
        self.redraw();
    }
    fn focus_edit(&mut self, f: Focus, s: String, all: bool) {
        self.focus = f;
        self.keyboard = A::None;
        self.edit.set(s, all);
        self.redraw();
    }
    fn popup_at(&mut self, x: i32, y: i32, rows: Vec<Row>) {
        self.popup = Some(Popup {
            x,
            y,
            rows,
            active: 0,
        });
        self.focus = Focus::List;
        self.redraw();
    }
    fn target_folder(&self) -> Option<PathBuf> {
        if self.sel.len() == 1
            && self
                .sel
                .first()
                .and_then(|i| self.entry(*i))
                .is_some_and(|e| e.dir)
        {
            return self.file(*self.sel.first()?);
        }
        self.path()
    }
    pub fn menu(&mut self, x: i32, y: i32, target: A) {
        use A::*;
        if self.modal.is_some() {
            return;
        }
        let mut rows = vec![];
        let mut row = |g, s: &str, a| rows.push(Row(g, s.into(), a));
        if let Tab(i) = target {
            row(0xe8a7, "Дублировать вкладку", Duplicate(i));
            row(0xe78b, "Открыть в новом окне", TabWindow(i));
            if let Some(p) = self.tabs.get(i).and_then(|t| t.path.clone()) {
                row(0xe718, "Закрепить в доке", DockPin(p));
            }
            row(0xe711, "Закрыть вкладку", Close(i));
            if !self.closed.is_empty() {
                row(0xe7a7, "Вернуть вкладку", Reopen);
            }
        } else if let Go(p) = target {
            row(0xe8e5, "Открыть", Go(p.clone()));
            row(0xe8a7, "В новой вкладке", GoTab(p.clone()));
            row(0xe718, "Закрепить в доке", DockPin(p.clone()));
            row(
                0xe735,
                if self.prefs.favorites.contains(&p) {
                    "Убрать из избранного"
                } else {
                    "В избранное"
                },
                Favorite(p),
            );
        } else if let Item(i) = target {
            if !self.sel.contains(&i) {
                self.select(i, false, false);
            }
            if self.sel.len() == 1 {
                row(0xe8e5, "Открыть", Open);
                if !self.entry(i).is_some_and(|e| e.dir) {
                    row(0xe8e5, "Открыть с помощью…", OpenWith);
                } else {
                    row(0xe8a7, "В новой вкладке", NewAt);
                    if let Some(p) = self.file(i) {
                        row(0xe718, "Закрепить в доке", DockPin(p));
                    }
                    row(
                        0xe735,
                        if self
                            .file(i)
                            .is_some_and(|p| self.prefs.favorites.contains(&p))
                        {
                            "Убрать из избранного"
                        } else {
                            "В избранное"
                        },
                        Pin,
                    );
                }
            }
            row(0xe8c8, "Копировать", Copy);
            row(0xe8c6, "Вырезать", Cut);
            row(0xe71b, "Копировать путь", CopyPath);
            if self.sel.len() == 1 {
                row(0xe8ac, "Переименовать", Rename);
            }
            if self.sel.len() == 1 {
                row(0xe946, "Свойства", Info);
            }
            row(0xe74d, "В корзину", Recycle);
        } else if target == SortMenu {
            for k in [
                crate::data::Sort::Name,
                crate::data::Sort::Date,
                crate::data::Sort::Size,
                crate::data::Sort::Type,
            ] {
                row(
                    if self.current().sort == k {
                        if self.current().desc {
                            0xe74b
                        } else {
                            0xe74a
                        }
                    } else {
                        0xe8cb
                    },
                    k.name(),
                    Sort(k),
                );
            }
        } else {
            if self.path().is_some() {
                if target != More {
                    self.sel.clear();
                }
                if target != More || self.prefs.view[2] == 1 || self.w - self.geo.side < 520 {
                    row(0xe8f4, "Создать папку", Create);
                }
                row(0xe8a5, "Текстовый документ", CreateText);
                row(0xe77f, "Вставить", Paste);
                row(
                    0xe735,
                    if self
                        .path()
                        .is_some_and(|p| self.prefs.favorites.contains(&p))
                    {
                        "Убрать из избранного"
                    } else {
                        "В избранное"
                    },
                    Favorite(self.path().unwrap()),
                );
                row(0xe718, "Закрепить в доке", DockPin(self.path().unwrap()));
                if self.sel.is_empty() {
                    row(0xe71b, "Копировать путь", CopyPath);
                }
                row(0xe8cb, "Сортировка", SortMenu);
                row(0xe72c, "Обновить", Refresh);
            }
            if self.path().is_none() {
                row(0xe710, "Новая вкладка", NewTab);
            }
            row(0xe78b, "Новое окно", NewWindow);
            if !self.closed.is_empty() {
                row(0xe7a7, "Вернуть вкладку", Reopen);
            }
            row(0xe713, "Настройки", Settings);
            if self.path().is_some() {
                row(0xe8b7, "Открыть в Проводнике", WindowsFolder);
            }
            row(
                if self.prefs.hidden { 0xe73e } else { 0xe7b3 },
                "Скрытые файлы",
                Hidden,
            );
            row(
                if self.prefs.dark { 0xe706 } else { 0xe708 },
                if self.prefs.dark {
                    "Светлая тема"
                } else {
                    "Тёмная тема"
                },
                Theme,
            );
        }
        self.popup_at(x, y, rows);
    }
    fn open_index(&mut self, i: usize) {
        if let Some(p) = self.file(i) {
            if self.entry(i).is_some_and(|e| e.dir) {
                self.go(Some(p));
            } else {
                let h = self.h;
                let tx = self.readers.tx.clone();
                thread::spawn(move || {
                    if crate::bridge::dispatch(h, &Job::Open(p), &Status::default()).is_err() {
                        send(&tx, h, Reply::OpenError);
                    }
                });
            }
        }
    }
    fn show_modal(&mut self, m: Modal) {
        match &m {
            Modal::CreateText => {
                self.focus_edit(Focus::Field, "Новый документ.txt".into(), true);
                self.edit.cursor -= 4;
            }
            Modal::Create => self.focus_edit(Focus::Field, "Новая папка".into(), true),
            Modal::Rename(p) => {
                self.focus_edit(Focus::Field, display(p), true);
                if self
                    .sel
                    .first()
                    .and_then(|i| self.entry(*i))
                    .is_some_and(|e| !e.dir)
                {
                    if let Some((part, _)) = self.edit.text.rsplit_once('.') {
                        if !part.is_empty() {
                            self.edit.cursor = part.chars().count();
                        }
                    }
                }
            }
            _ => self.focus = Focus::List,
        }
        self.modal = Some(m);
        self.redraw();
    }
    fn confirm(&mut self) {
        let Some(m) = self.modal.take() else {
            return;
        };
        let s = self.edit.text.clone();
        if matches!(m, Modal::Create | Modal::CreateText | Modal::Rename(_)) && !valid_name(&s) {
            self.modal = Some(m);
            self.toast("Недопустимое имя файла");
            return;
        }
        self.focus = Focus::List;
        match m {
            Modal::Settings => {}
            Modal::ConfirmDefault(on) => {
                if self.testing || self.changing {
                    return;
                }
                self.changing = true;
                self.settings();
                let tx = self.readers.tx.clone();
                let h = self.h;
                thread::spawn(move || {
                    send(
                        &tx,
                        h,
                        Reply::Integration(
                            crate::associations::change(on).map_err(|e| e.to_string()),
                        ),
                    )
                });
            }
            Modal::CreateText => {
                if let Some(base) = self.path() {
                    let path = base.join(s);
                    let tx = self.readers.tx.clone();
                    let h = self.h;
                    thread::spawn(move || {
                        let result = std::fs::File::create_new(&path)
                            .map(|_| path)
                            .map_err(|e| e.to_string());
                        send(&tx, h, Reply::NewFile(result));
                    });
                }
            }
            Modal::Create => {
                if let Some(p) = self.path() {
                    self.start_job(Job::Create(p, s), 0);
                }
            }
            Modal::Rename(p) => {
                if display(&p) != s {
                    self.start_job(Job::Rename(p, s), 0);
                }
            }
            Modal::Delete(v) => self.start_job(Job::Recycle(v), 0),
            Modal::Drop(v, p, cut) => self.start_job(Job::Transfer(v, p, cut), 0),
            Modal::Error(_) => {}
        }
    }
    pub fn act(&mut self, a: A, x: i32, y: i32) {
        use A::*;
        if self.changing {
            return;
        }
        if self.modal.is_some()
            && !matches!(a, Field | OK | Cancel | Stop)
            && !(matches!(self.modal, Some(Modal::Settings))
                && matches!(
                    a,
                    Associations | Separate | Shortcut | Customize(..) | PrefPage(_)
                ))
        {
            return;
        }
        self.popup = Option::None;
        self.hint.clear();
        timer(self.h, 6, 0);
        self.keyboard = None;
        if !matches!(a, Field | OK | Popup) {
            self.focus = Focus::List;
        }
        match a {
            None | Popup | Scroll => {}
            Blank => self.sel.clear(),
            Home => self.go(Option::None),
            Go(p) => self.go(Some(p)),
            WindowsFolder | Bin => {
                let Some(root) = std::env::var_os("SystemRoot") else {
                    return;
                };
                let exe = PathBuf::from(root).join("explorer.exe");
                if !exe.is_absolute() {
                    return;
                }
                let mut cmd = std::process::Command::new(exe);
                if a == Bin {
                    cmd.arg("shell:RecycleBinFolder");
                } else if let Some(p) = self.path().filter(|p| p.is_absolute()) {
                    cmd.arg(p);
                }
                if cmd.spawn().is_err() {
                    self.toast("Не удалось открыть Проводник Windows");
                }
            }
            Settings => {
                self.settings_tab = 0;
                self.settings();
            }
            Side => {
                self.prefs.view[1] = if self.prefs.view[1] == 2 { 0 } else { 2 };
                self.persist();
            }
            PrefPage(i) => {
                self.settings_tab = i;
                self.keyboard = PrefPage(i);
            }
            Customize(k, v) => {
                if let Some(n) = self.prefs.view.get_mut(k) {
                    *n = v;
                    if k == 3 || k == 4 || k == 5 {
                        self.desktop_theme();
                    }
                    self.keyboard = Customize(k, v);
                    self.persist();
                }
            }
            DockPin(p) => {
                if !self.testing && crate::routes::pin(self.h, &p) {
                    self.toast("Папка закреплена в доке");
                } else {
                    self.toast("Запустите Pixel Desktop 5.0, чтобы закрепить папку");
                }
            }

            Associations => {
                self.show_modal(Modal::ConfirmDefault(!self.integrated));
            }
            Separate => {
                self.prefs.separate = !self.prefs.separate;
                self.persist();
            }
            Shortcut => {
                if !self.testing {
                    let enable = !self.prefs.shortcut;
                    self.hotkey = crate::routes::shortcut(self.h, enable);
                    if enable && !self.hotkey {
                        self.toast("Сочетание занято в Windows");
                    } else {
                        self.prefs.shortcut = enable;
                        self.persist();
                    }
                }
            }
            NewWindow => self.separate_window(self.path()),
            TabWindow(i) => {
                if let Some(t) = self.tabs.get(i) {
                    self.separate_window(t.path.clone());
                }
            }
            Duplicate(i) => {
                if self.tabs.len() >= 24 {
                    self.toast("Открыто 24 вкладки");
                    return;
                }
                if i < self.tabs.len() {
                    self.stash();
                    let tab = self.tabs[i].clone();
                    self.tabs.insert(i + 1, tab);
                    self.tab = i + 1;
                    self.load_tab();
                }
            }
            Reopen => {
                if self.tabs.len() < 24 {
                    if let Some(t) = self.closed.pop() {
                        self.stash();
                        self.tab = self.tabs.len();
                        self.tabs.push(t);
                        self.load_tab();
                    } else {
                        self.toast("Нет закрытых вкладок");
                    }
                }
            }
            Info | OpenWith => {
                if self.sel.len() == 1 {
                    if let Some(path) = self.selected().pop() {
                        let h = self.h;
                        let tx = self.readers.tx.clone();
                        thread::spawn(move || {
                            if !crate::ops::shell_dialog(h, path, a == OpenWith) {
                                send(&tx, h, Reply::OpenError);
                            }
                        });
                    }
                }
            }
            CreateText => {
                if self.path().is_some() && self.error.is_empty() {
                    self.show_modal(Modal::CreateText);
                }
            }
            NewTab => self.new_tab(Option::None),
            GoTab(p) => self.new_tab(Some(p)),
            Tab(i) => {
                if i < self.tabs.len() && self.tab != i {
                    self.stash();
                    self.tab = i;
                    self.load_tab();
                }
            }
            Close(i) => {
                if i < self.tabs.len() {
                    if self.tabs.len() == 1 {
                        post(self.h, 0x10);
                    } else {
                        let closing = self.tab == i;
                        if closing {
                            self.stash();
                        }
                        self.closed.push(self.tabs.remove(i));
                        if self.closed.len() > 24 {
                            self.closed.remove(0);
                        }
                        if self.tab > i || self.tab == self.tabs.len() {
                            self.tab = self.tab.saturating_sub(1);
                        }
                        if closing {
                            self.load_tab();
                        }
                    }
                }
            }
            Back => self.history(true),
            Forward => self.history(false),
            Up => {
                if let Some(p) = self.path() {
                    let parent = p.parent().map(|v| v.to_owned());
                    if self
                        .current()
                        .back
                        .last()
                        .is_some_and(|t| t.path == parent && t.query.is_empty())
                    {
                        self.history(true);
                    } else {
                        self.go(parent);
                    }
                    self.reveal = p.file_name().map(|v| v.to_owned());
                }
            }
            Refresh => self.reload(true),
            Path => {
                let s = self
                    .path()
                    .map_or(String::new(), |p| p.to_string_lossy().into_owned());
                self.focus_edit(Focus::Path, s, true);
            }
            Find if self.path().is_none() => self.act(A::Path, x, y),
            Find => self.focus_edit(Focus::Search, self.current().query.clone(), true),
            Clear => {
                self.cur().query.clear();
                self.focus = Focus::List;
                self.cur().scroll = 0;
                self.filter();
            }
            Theme => {
                self.prefs.dark = !self.prefs.dark;
                self.prefs.view[3] = if self.prefs.dark { 2 } else { 1 };
                self.persist();
            }
            Min => system(self.h, 0xf020),
            Max => system(self.h, if zoomed(self.h) { 0xf120 } else { 0xf030 }),
            Exit => post(self.h, 0x10),
            Item(i) => {
                self.last_item = Some(i);
                self.select(i, key(17), key(16));
            }
            Sort(sort) => self.reorder(sort),
            Grid(grid) => {
                self.cur().grid = grid;
                self.prefs.grid = grid;
                self.cur().scroll = 0;
                self.persist();
                self.animate(true);
            }
            More | SortMenu => self.menu(x, y, a),
            Create => {
                if self.path().is_some() && self.error.is_empty() {
                    self.show_modal(Modal::Create);
                } else {
                    self.toast("Сначала откройте папку");
                }
            }
            Open => {
                if let Some(&i) = self.sel.first() {
                    self.open_index(i);
                }
            }
            NewAt => {
                if let Some(p) = self.target_folder() {
                    self.new_tab(Some(p));
                }
            }
            Copy | Cut => {
                let files = self.selected();
                if !files.is_empty() {
                    let cut = a == Cut;
                    if copy_files(self.h, &files, cut) {
                        self.cut_seq = unsafe { GetClipboardSequenceNumber() };
                        self.cut = if cut { files } else { vec![] };
                        self.toast(if cut {
                            "Выбрано для перемещения"
                        } else {
                            "Скопировано в буфер"
                        });
                    } else {
                        self.toast("Буфер обмена недоступен");
                    }
                }
            }
            Paste => {
                if let Some(dest) = self.path() {
                    let (files, cut, seq) = read_files(self.h);
                    if files.is_empty() {
                        self.toast("В буфере нет файлов");
                    } else {
                        self.start_job(Job::Transfer(files, dest, cut), if cut { seq } else { 0 });
                    }
                }
            }
            Recycle => {
                if !self.sel.is_empty() {
                    self.show_modal(Modal::Delete(self.selected()));
                }
            }
            Rename => {
                if self.sel.len() == 1 {
                    if let Some(p) = self.selected().pop() {
                        self.show_modal(Modal::Rename(p));
                    }
                }
            }
            Pin => {
                if let Some(p) = self.target_folder() {
                    self.act(Favorite(p), x, y);
                }
            }
            Favorite(p) => {
                if self.prefs.favorites.contains(&p) {
                    self.prefs.favorites.retain(|q| q != &p);
                    self.toast("Удалено из избранного");
                } else {
                    self.prefs.favorites.push(p);
                    self.toast("Добавлено в избранное");
                }
                self.persist();
            }
            CopyPath => {
                let mut v = self.selected();
                if v.is_empty() {
                    v.extend(self.path());
                }
                if !v.is_empty() {
                    copy_text(
                        self.h,
                        &v.iter()
                            .map(|p| p.to_string_lossy())
                            .collect::<Vec<_>>()
                            .join("\r\n"),
                    );
                    self.toast("Путь скопирован");
                }
            }
            Hidden => {
                self.prefs.hidden = !self.prefs.hidden;
                self.persist();
                self.reload(true);
            }
            OK => self.confirm(),
            Cancel => {
                self.modal = Option::None;
                self.focus = Focus::List;
            }
            Field => self.focus = Focus::Field,
            Stop => {
                if let Some(op) = &self.work {
                    op.state.stop();
                } else if self.pending.is_some() {
                    self.readers.cancel();
                    self.pending = Option::None;
                    self.error = "Чтение отменено".into();
                }
            }
        }
        self.redraw();
    }
    fn keyboard_event(&mut self, n: usize, alt: bool) {
        let (ctrl, shift) = (key(17), key(16));
        let h = self.h;
        if let Some(p) = self.popup.as_mut() {
            let len = p.rows.len();
            match n {
                38 => p.active = (p.active + len - 1) % len,
                40 => p.active = (p.active + 1) % len,
                13 => {
                    let (a, x, y) = (p.rows[p.active].2.clone(), p.x, p.y);
                    self.act(a, x, y);
                }
                27 => self.popup = None,
                _ => {}
            }
            self.redraw();
            return;
        }
        if n == 27 && (self.dragging || self.rubber.is_some() || self.caret_drag) {
            if let Some(m) = self.rubber.take() {
                self.sel = m.base;
            }
            self.caret_drag = false;
            self.pressed = A::None;
            self.dragging = false;
            timer(h, 5, 0);
            capture(h, false);
            self.redraw();
            return;
        }
        if n == 27 {
            if self.modal.is_some() {
                self.act(A::Cancel, 0, 0);
            } else if self.editing() {
                if self.focus == Focus::Search {
                    self.act(A::Clear, 0, 0);
                }
                self.focus = Focus::List;
            } else if self.work.is_some() || self.pending.is_some() {
                self.act(A::Stop, 0, 0);
            } else if !self.current().query.is_empty() {
                self.act(A::Clear, 0, 0);
            } else {
                self.sel.clear();
                self.keyboard = A::None;
                self.focus = Focus::List;
            }
            self.redraw();
            return;
        }
        if self.editing() && !alt && self.edit.key(h, n, ctrl, shift) {
            self.search_changed();
            return;
        }
        if matches!(self.modal, Some(Modal::Settings)) {
            let actions: Vec<_> = self
                .hits
                .iter()
                .filter(|h| {
                    matches!(
                        h.a,
                        A::PrefPage(_)
                            | A::Customize(..)
                            | A::Associations
                            | A::Separate
                            | A::Shortcut
                            | A::Cancel
                    )
                })
                .map(|h| h.a.clone())
                .collect();
            if actions.is_empty() {
                return;
            }
            let count = actions.len();
            let i = actions.iter().position(|a| *a == self.keyboard);
            if matches!(n, 9 | 38 | 40) {
                let reverse = n == 38 || (n == 9 && shift);
                let k = i.map_or(if reverse { count - 1 } else { 0 }, |v| {
                    (v + if reverse { count - 1 } else { 1 }) % count
                });
                self.keyboard = actions[k].clone();
                self.focus = Focus::Tools;
                self.redraw();
            } else if matches!(n, 13 | 32) && i.is_some() {
                self.act(self.keyboard.clone(), 0, 0);
            }
            return;
        }
        if self.modal.is_some() {
            if n == 13 {
                self.act(A::OK, 0, 0);
            }
            return;
        }
        if n == 13 && self.focus == Focus::Path {
            let p = self.edit.text.trim().trim_matches('"');
            if p.is_empty() {
                self.go(None);
                return;
            }
            let path = Path::new(p);
            let path = if path.is_absolute() {
                path.to_owned()
            } else if let Some(base) = self.path() {
                base.join(path)
            } else {
                self.toast("Введите полный путь к папке");
                return;
            };
            match std::path::absolute(&path) {
                Ok(p) => self.go(Some(p)),
                Err(e) => self.toast(&e.to_string()),
            }
            return;
        }
        if matches!(n, 13 | 40) && self.focus == Focus::Search {
            self.focus = Focus::List;
            if !self.list.is_empty() {
                self.select(0, false, false);
            }
            self.redraw();
            return;
        }
        if n == 9 && !ctrl {
            let items = self
                .hits
                .iter()
                .map(|h| &h.a)
                .filter(|a| !matches!(a, A::Blank | A::None | A::Item(_) | A::Scroll | A::Popup))
                .cloned()
                .collect::<Vec<_>>();
            let len = items.len();
            if len > 0 {
                let i = items.iter().position(|a| *a == self.keyboard).map_or(
                    if shift { len - 1 } else { 0 },
                    |i| {
                        if shift {
                            (i + len - 1) % len
                        } else {
                            (i + 1) % len
                        }
                    },
                );
                self.keyboard = items[i].clone();
                self.focus = Focus::Tools;
                self.redraw();
            }
            return;
        }
        if self.focus == Focus::Tools && matches!(n, 13 | 32) {
            self.act(self.keyboard.clone(), self.w / 2, 150);
            return;
        }
        let a = if alt {
            match n {
                13 => A::Info,
                37 => A::Back,
                39 => A::Forward,
                38 => A::Up,
                68 => A::Path,
                _ => return,
            }
        } else if ctrl {
            match n {
                76 => A::Path,
                69 if shift => A::WindowsFolder,
                70 | 69 => A::Find,
                188 => A::Settings,
                84 if shift => A::Reopen,
                84 => A::NewTab,
                87 => A::Close(self.tab),
                9 => A::Tab(
                    (self.tab + if shift { self.tabs.len() - 1 } else { 1 }) % self.tabs.len(),
                ),
                78 if shift => A::Create,
                78 => A::NewWindow,
                67 if shift => A::CopyPath,
                67 => A::Copy,
                88 => A::Cut,
                86 => A::Paste,
                82 => A::Refresh,
                72 => A::Hidden,
                65 => {
                    self.sel = (0..self.list.len()).collect();
                    self.redraw();
                    return;
                }
                _ => return,
            }
        } else if self.editing() {
            return;
        } else {
            match n {
                113 => A::Rename,
                116 => A::Refresh,
                46 => A::Recycle,
                8 => A::Back,
                13 => A::Open,
                93 | 121 if n == 93 || shift => {
                    let a = self.sel.first().copied().map_or(A::Blank, A::Item);
                    self.menu(self.w / 2, 166, a);
                    return;
                }
                32..=40 if n != 32 || !self.sel.is_empty() => {
                    let g = &self.geo;
                    let page = (g.body.h() / g.step.max(1)).max(1);
                    let cols = g.cols.max(1);
                    if self.list.is_empty() {
                        if n == 33 || n == 34 {
                            self.shift_scroll(
                                self.current().scroll
                                    + if n == 33 { -g.body.h() } else { g.body.h() },
                            );
                        }
                        return;
                    }
                    let last = self.list.len() - 1;
                    let old = self.cursor as i32;
                    let k = match n {
                        36 => 0,
                        35 => last as i32,
                        37 => old - 1,
                        39 => old + 1,
                        38 => old - cols,
                        40 => old + cols,
                        33 => old - cols * page,
                        34 => old + cols * page,
                        _ => old,
                    };
                    let i = if self.sel.is_empty() && matches!(n, 37..=40) {
                        0
                    } else {
                        k.clamp(0, last as i32) as usize
                    };
                    let row = i as i32 / cols * g.step;
                    let y = self
                        .current()
                        .scroll
                        .clamp((row + g.step - g.body.h()).clamp(0, row), row);
                    self.focus = Focus::List;
                    self.keyboard = A::None;
                    self.select(i, n == 32, shift);
                    self.shift_scroll(y);
                    return;
                }
                _ => return,
            }
        };
        self.act(a, 0, 0);
    }
    fn hover_label(&self) -> String {
        use A::*;
        if self.popup.is_some() || self.modal.is_some() || self.dragging || self.pressed != None {
            return String::new();
        }
        match &self.hover {
            Side => "Скрыть или показать навигацию",
            Grid(true) => "Плитки",
            Grid(false) => "Список",
            Settings => "Настройки   Ctrl+,",
            More => "Ещё",
            Create => "Создать папку   Ctrl+Shift+N",
            NewTab => "Добавить вкладку   Ctrl+T",
            Back => "Назад   Alt+←",
            Forward => "Вперёд   Alt+→",
            Up => "Вверх   Alt+↑",
            Refresh => "Обновить   F5",
            Find => "Поиск в папке   Ctrl+F",
            Path => "Изменить адрес   Ctrl+L",
            Copy => "Копировать   Ctrl+C",
            Cut => "Вырезать   Ctrl+X",
            Paste => "Вставить   Ctrl+V",
            Rename => "Переименовать   F2",
            Recycle => "В корзину   Del",
            Go(p) if self.geo.side < 110 => return self.title(p),
            Tab(i) => {
                return self
                    .tabs
                    .get(*i)
                    .and_then(|t| t.path.as_ref())
                    .map(|p| p.display().to_string())
                    .unwrap_or_default()
            }
            Item(i) => {
                return self
                    .entry(*i)
                    .filter(|f| f.name.chars().count() > if self.current().grid { 13 } else { 28 })
                    .map(|f| f.name.clone())
                    .unwrap_or_default()
            }
            _ => "",
        }
        .into()
    }
    fn move_tab(&mut self, from: usize, to: usize) {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return;
        }
        let t = self.tabs.remove(from);
        self.tabs.insert(to, t);
        self.tab = if self.tab == from {
            to
        } else if from < self.tab && self.tab <= to {
            self.tab - 1
        } else if to <= self.tab && self.tab < from {
            self.tab + 1
        } else {
            self.tab
        };
        self.redraw();
    }
    fn place_caret(&mut self, x: i32, extend: bool) {
        let b = self.geo.editor;
        let Some(canvas) = self.canvas.as_mut() else {
            return;
        };
        let count = (b.w() / 9).max(1) as usize;
        let start = self.edit.cursor.saturating_sub(count.saturating_sub(1));
        let text: Vec<char> = self.edit.text.chars().skip(start).take(count * 3).collect();
        let (mut l, mut r) = (0, text.len());
        while l < r {
            let n = (l + r) / 2;
            let at = canvas.measure(&text[..n].iter().collect::<String>(), 15);
            let next = canvas.measure(&text[..=n].iter().collect::<String>(), 15);
            if (x - b.x) * 2 < at + next {
                r = n;
            } else {
                l = n + 1;
            }
        }
        self.edit.cursor = start + l;
        if !extend {
            self.edit.anchor = self.edit.cursor;
        }
        self.redraw();
    }
    fn stretch(&mut self, x: i32, y: i32) {
        let scroll = self.current().scroll;
        let Some(m) = self.rubber.as_mut() else {
            return;
        };
        let g = &self.geo;
        let b = g.body;
        let x = x.clamp(b.x, b.r);
        let y = y.clamp(b.y, b.b) + scroll;
        m.pos = (x, y);
        let (x0, y0) = m.start;
        if !m.active && (x - x0).abs().max((y - y0).abs()) < 5 {
            return;
        }
        m.active = true;
        let cols = g.cols.max(1) as usize;
        let pitch = ((b.w() - 13) / cols as i32).max(1);
        let col = |x: i32| ((x - b.x - 3) / pitch).clamp(0, cols as i32 - 1) as usize;
        let row = |y: i32| ((y - b.y).max(0) / g.step.max(1)) as usize;
        let start = row(y.min(y0));
        let end = row(y.max(y0)).min(self.list.len() / cols);
        if key(17) {
            self.sel.clone_from(&m.base);
        } else {
            self.sel.clear();
        }
        for i in start..=end {
            let first = i * cols + col(x.min(x0));
            let last = (i * cols + col(x.max(x0)) + 1).min(self.list.len());
            self.sel.extend(first..last);
        }
        self.cursor = self.sel.last().copied().unwrap_or(0);
        self.anchor = self.sel.first().copied().unwrap_or(0);
        self.redraw();
    }
    fn edge_scroll(&mut self) {
        let (x, y) = self.pointer;
        let b = self.geo.body;
        if !self.dragging && !self.rubber.as_ref().is_some_and(|m| m.active) {
            timer(self.h, 5, 0);
            return;
        }
        if x < b.x || x > b.r || y < b.y - 4 || y > b.b + 6 {
            return;
        }
        let delta = if y < b.y + 24 {
            -1
        } else if y > b.b - 24 {
            1
        } else {
            0
        };
        if delta != 0 {
            self.shift_scroll(self.current().scroll + delta * (self.geo.step / 3).clamp(8, 29));
            self.stretch(x, y);
        }
    }
    pub fn dropped_on(&mut self, files: Vec<PathBuf>, a: A, cut: bool) {
        if cut && !matches!(a, A::Go(_) | A::Item(_) | A::Tab(_)) {
            return;
        }
        let dest = match a {
            A::Tab(i) => self.tabs.get(i).and_then(|t| t.path.clone()),
            A::Go(p) => Some(p),
            A::Item(i) if self.entry(i).is_some_and(|e| e.dir) => self.file(i),
            _ if cut => return,
            _ => self.path(),
        };
        if let Some(p) = dest {
            if cut && files.iter().all(|v| v.parent() == Some(&p)) {
                return;
            }
            if !files.is_empty() && !files.iter().any(|v| p.starts_with(v)) {
                self.show_modal(Modal::Drop(files, p, cut));
            }
        } else {
            self.toast("Сначала откройте папку");
        }
    }
    pub fn event(&mut self, msg: u32, wp: usize, lp: H) {
        let (x, y) = pos(lp);
        let (x, y) = ((x as f32 / self.k) as i32, (y as f32 / self.k) as i32);
        match msg {
            WAKE => self.receive(),
            PULSE => self.bench_step(),
            0x113 => match wp {
                1 => self.tick(),
                5 => self.edge_scroll(),
                8 => {
                    if let Some(work) = &self.work {
                        crate::routes::progress(
                            self.h,
                            work.phase,
                            work.state.pct.load(std::sync::atomic::Ordering::Relaxed),
                        );
                    } else {
                        timer(self.h, 8, 0);
                    }
                }
                6 => {
                    timer(self.h, 6, 0);
                    self.hint = self.hover_label();
                    if !self.hint.is_empty() {
                        self.redraw();
                    }
                }
                4 => {
                    timer(self.h, 4, 0);
                    self.notify = true;
                }
                2 => {
                    timer(self.h, 2, 0);
                    self.toast.clear();
                    self.redraw();
                }
                3 => {
                    timer(self.h, 3, 0);
                    self.bench_step();
                }
                _ => {}
            },
            0x1a | 0x320 => {
                self.desktop_theme();
                self.redraw();
            }
            7 | 8 => {
                self.active = msg == 7;
                if !self.active {
                    self.popup = None;
                }
                self.redraw();
            }
            0x100 | 0x104 => self.keyboard_event(wp, msg == 0x104),
            0x102 if self.editing() && !key(17) && wp >= 32 => {
                if (0xd800..=0xdbff).contains(&wp) {
                    self.high = wp as u16;
                    return;
                }
                let mut u = wp as u32;
                if (0xdc00..=0xdfff).contains(&wp) && self.high != 0 {
                    u = 65536 + ((self.high as u32 - 0xd800) << 10) + (u - 0xdc00);
                }
                self.high = 0;
                if let Some(c) = char::from_u32(u) {
                    self.edit.add(&c.to_string());
                    self.search_changed();
                }
            }
            0x102
                if wp > 32
                    && !key(17)
                    && self.modal.is_none()
                    && self.popup.is_none()
                    && self.focus == Focus::List
                    && !self.list.is_empty() =>
            {
                if let Some(letter) = char::from_u32(wp as u32).filter(|c| !c.is_control()) {
                    let tick = now();
                    let key = letter.to_lowercase().to_string();
                    if tick.saturating_sub(self.typed) > 900 || self.prefix.len() > 768 {
                        self.prefix.clear();
                    }
                    self.typed = tick;
                    let repeat = self.prefix == key;
                    let start = if self.sel.is_empty() {
                        0
                    } else if self.prefix.is_empty() || repeat {
                        self.cursor + 1
                    } else {
                        self.cursor
                    };
                    if !repeat {
                        self.prefix += &key;
                    }
                    let n = self.list.len();
                    if let Some(i) = (0..n)
                        .map(|d| (start + d) % n)
                        .find(|i| self.files[self.list[*i]].lower.starts_with(&self.prefix))
                    {
                        self.select(i, false, false);
                        self.scroll_to = Some(i);
                    }
                }
            }
            0x200 | 0x2a3 => {
                let hit = if msg == 0x200 {
                    self.hit(x, y)
                } else {
                    A::None
                };
                if self.pressed == A::Scroll {
                    let g = &self.geo;
                    let range = (g.track.h() - g.thumb.h()).max(1);
                    self.shift_scroll(
                        self.offset
                            + ((y - self.thumb_y) as i64 * g.max as i64 / range as i64) as i32,
                    );
                    return;
                }
                if msg == 0x200 {
                    self.pointer = (x, y);
                    if self.caret_drag {
                        self.place_caret(x, true);
                        return;
                    }
                    if self.rubber.is_some() {
                        self.stretch(x, y);
                        if self.rubber.as_ref().is_some_and(|m| m.active) {
                            timer(self.h, 5, 35);
                        }
                        return;
                    }
                }
                if matches!(self.pressed, A::Item(_))
                    && msg == 0x200
                    && (x - self.origin.0).abs().max((y - self.origin.1).abs()) > 6
                    && !self.dragging
                {
                    self.dragging = true;
                    timer(self.h, 5, 35);
                    if let A::Item(i) = self.pressed {
                        if !self.sel.contains(&i) {
                            self.select(i, false, false);
                        }
                    }
                    self.redraw();
                }
                if msg == 0x200
                    && self.dragging
                    && !self.testing
                    && (x < 0 || x >= self.w || y < 0 || y >= self.ht)
                {
                    self.external = self.selected();
                    self.dragging = false;
                    self.pressed = A::None;
                    timer(self.h, 5, 0);
                    capture(self.h, false);
                    post(self.h, 0x8322);
                    self.redraw();
                    return;
                }
                if hit != self.hover {
                    timer(
                        self.h,
                        6,
                        if msg == 0x200
                            && hit != A::None
                            && self.pressed == A::None
                            && !self.testing
                        {
                            650
                        } else {
                            0
                        },
                    );
                    if !self.hint.is_empty() {
                        self.hint.clear();
                        self.redraw();
                    }
                    self.touch(&self.last_hover);
                    self.touch(&self.hover);
                    self.touch(&hit);
                    self.last_hover = std::mem::replace(&mut self.hover, hit);
                    self.animate(false);
                }
            }
            0x201 => {
                if !self.hint.is_empty() {
                    self.hint.clear();
                    self.redraw();
                }
                timer(self.h, 6, 0);
                let a = self.hit(x, y);
                if self.popup.is_some() && a == A::None {
                    self.popup = None;
                    self.redraw();
                    return;
                }
                if matches!(
                    (&a, self.focus),
                    (A::Field, Focus::Field) | (A::Path, Focus::Path) | (A::Find, Focus::Search)
                ) && self.geo.editor.has(x, y)
                {
                    self.place_caret(x, key(16));
                    self.caret_drag = true;
                    capture(self.h, true);
                    return;
                }
                if self.modal.is_none()
                    && self.popup.is_none()
                    && self.path().is_some()
                    && self.geo.body.has(x, y)
                    && !self.list.is_empty()
                    && (a == A::Blank
                        || matches!(a,A::Item(i) if !self.current().grid && !self.sel.contains(&i) && x>self.geo.body.x+self.geo.body.w()*3/5))
                {
                    let start = (x, y + self.current().scroll);
                    self.rubber = Some(Rubber {
                        start,
                        pos: start,
                        active: false,
                        base: self.sel.clone(),
                    });
                }
                self.pressed = a.clone();
                self.origin = (x, y);
                self.dragging = false;
                if a == A::Scroll {
                    self.thumb_y = y;
                    self.offset = self.current().scroll;
                }
                capture(self.h, true);
                self.touch(&a);
            }
            0x202 => {
                let hit = self.hit(x, y);
                let down = std::mem::take(&mut self.pressed);
                timer(self.h, 5, 0);
                capture(self.h, false);
                if std::mem::take(&mut self.caret_drag) {
                    return;
                }
                if self.rubber.take().is_some_and(|m| m.active) {
                    self.focus = Focus::List;
                    self.redraw();
                    return;
                }
                if let (A::Tab(from), A::Tab(to) | A::Close(to)) = (&down, &hit) {
                    if from != to && (self.origin.0 - x).abs() > 8 {
                        self.move_tab(*from, *to);
                        return;
                    }
                }
                if self.dragging {
                    self.dragging = false;
                    if matches!(hit, A::Item(_) | A::Go(_) | A::Tab(_)) {
                        self.dropped_on(self.selected(), hit, !key(17));
                    }
                    self.redraw();
                } else if down == hit && hit != A::None {
                    self.act(hit, x, y);
                } else {
                    self.touch(&down);
                }
            }
            0x203 => {
                if let A::Item(i) = self.hit(x, y) {
                    if !self.testing && (key(17) || key(16)) {
                        self.event(0x201, wp, lp);
                    } else if self.last_item.take() == Some(i) {
                        self.open_index(i);
                    } else {
                        self.event(0x201, wp, lp);
                    }
                } else {
                    self.event(0x201, wp, lp);
                }
            }
            0x205 => {
                if self.popup.is_some() {
                    self.popup = None;
                    self.redraw();
                } else {
                    self.menu(x, y, self.hit(x, y));
                }
            }
            0x208 => match self.hit(x, y) {
                A::Tab(i) => self.act(A::Close(i), x, y),
                A::Go(p) => self.new_tab(Some(p)),
                A::Item(i) if self.entry(i).is_some_and(|f| f.dir) => self.new_tab(self.file(i)),
                _ => {}
            },
            0x20b if self.modal.is_none() => self.history(wp >> 16 == 1),
            0x215 => {
                timer(self.h, 5, 0);
                self.caret_drag = false;
                self.rubber = None;
                self.pressed = A::None;
                self.dragging = false;
            }
            0x20a if self.modal.is_none() => {
                let delta = (wp >> 16) as i16 as i32;
                self.wheel += delta;
                let n = self.wheel / 120;
                self.wheel %= 120;
                if n == 0 {
                    return;
                }
                if !self.hint.is_empty() {
                    self.hint.clear();
                    self.redraw();
                }
                if key(17) && self.path().is_some() && !self.testing && self.popup.is_none() {
                    let index = if self.current().grid { 8 } else { 0 };
                    let levels = [1u8, 0, 2];
                    let prev = levels
                        .iter()
                        .position(|v| *v == self.prefs.view[index])
                        .unwrap_or(1);
                    self.prefs.view[index] =
                        levels[(prev as i32 + n.signum()).clamp(0, 2) as usize];
                    self.scroll_to = self.sel.first().copied().or(Some(
                        (self.current().scroll / self.geo.step.max(1) * self.geo.cols.max(1))
                            as usize,
                    ));
                    self.persist();
                    self.redraw();
                    return;
                }
                if self.popup.take().is_some() {
                    self.redraw();
                }
                if self.test.is_none()
                    && lp != 0
                    && mouse_local(self.h, lp).0 < (self.geo.side as f32 * self.k) as i32
                    && self.geo.aside_max > 0
                {
                    self.aside = (self.aside - n * 80).clamp(0, self.geo.aside_max);
                    self.redraw();
                } else {
                    self.shift_scroll(
                        self.current().scroll
                            - n * self.geo.step.max(40)
                                * if self.current().grid || self.path().is_none() {
                                    1
                                } else {
                                    3
                                },
                    );
                }
            }
            0x233 => {
                let (px, py) = drop_point(wp as H);
                let dest = self.hit((px as f32 / self.k) as i32, (py as f32 / self.k) as i32);
                let paths = dropped(wp as H);
                if self.modal.is_none() {
                    self.dropped_on(paths, dest, false);
                }
            }
            _ => {}
        }
    }
}
