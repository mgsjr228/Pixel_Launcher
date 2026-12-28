use std::{collections::BTreeMap, fs, io, path::Path};
pub const BOUNDS: &[(&str, i32, i32, i32)] = &[
    ("Island", 1, 0, 1),
    ("IslandPosition", 0, 0, 2),
    ("ChipWidth", 164, 100, 288),
    ("WindowGap", 6, 0, 32),
    ("WindowSplit", 50, 30, 70),
    ("WinControls", 1, 0, 1),
    ("IslandAuto", 1, 0, 1),
    ("IslandHide", 1, 0, 1),
    ("IslandDelay", 270, 0, 1500),
    ("IslandLeave", 520, 100, 2200),
    ("IslandX", 50, 0, 100),
    ("IslandW", 238, 152, 380),
    ("IslandScale", 100, 70, 140),
    ("IslandSpeed", 215, 100, 450),
    ("IslandStart", 0, 0, 4),
    ("IslandMedia", 1, 0, 1),
    ("IslandStats", 1, 0, 1),
    ("IslandFiles", 1, 0, 1),
    ("IslandApp", 1, 0, 1),
    ("FocusTime", 25, 1, 90),
    ("BreakTime", 5, 1, 30),
    ("RestTime", 15, 1, 60),
    ("Board", 0, 0, 1),
    ("BoardX", 94, 0, 100),
    ("BoardY", 16, 0, 100),
    ("BoardSize", 100, 60, 165),
    ("BoardKind", 0, 0, 2),
    ("FilesOpen", 1, 0, 1),
    ("FilesHome", 0, 0, 2),
    ("FilesColor", 1, 0, 1),
    ("FilesTheme", 1, 0, 1),
    ("DockBin", 1, 0, 1),
    ("Badges", 1, 0, 1),
    ("Theme", 0, 0, 2),
    ("Opacity", 97, 65, 100),
    ("Corner", 26, 4, 36),
    ("Scale", 100, 75, 150),
    ("Shadow", 1, 0, 1),
    ("DockSize", 100, 65, 150),
    ("Space", 12, 6, 28),
    ("DockAlign", 1, 0, 2),
    ("Bottom", 0, 0, 100),
    ("Style", 0, 0, 2),
    ("Dots", 1, 0, 1),
    ("Live", 1, 0, 1),
    ("Running", 1, 0, 1),
    ("Full", 1, 0, 1),
    ("Hints", 1, 0, 1),
    ("Width", 390, 292, 520),
    ("Height", 555, 360, 1020),
    ("HideBar", 1, 0, 1),
    ("EdgeDepth", 4, 1, 48),
    ("EdgeDelay", 350, 0, 2000),
    ("EdgeArea", 1, 0, 2),
    ("EdgeClose", 100, 0, 3000),
    ("ReserveTop", 1, 0, 1),
    ("BarHeight", 32, 28, 44),
    ("BarDate", 1, 0, 1),
    ("BarAudio", 1, 0, 1),
    ("BarKeys", 1, 0, 1),
    ("BarAuto", 1, 0, 1),
    ("Side", 1, 0, 1),
    ("Inset", 0, 0, 280),
    ("Top", 0, 0, 85),
    ("Media", 0, 0, 2),
    ("Level", 1, 0, 1),
    ("Sound", 1, 0, 1),
    ("StatusTime", 1, 0, 1),
    ("Network", 1, 0, 1),
    ("Power", 1, 0, 1),
    ("Clock", 0, 0, 1),
    ("ClockStyle", 0, 0, 2),
    ("ClockSize", 100, 45, 170),
    ("ClockX", 8, 0, 100),
    ("ClockY", 13, 0, 100),
    ("Date", 1, 0, 1),
    ("Seconds", 1, 0, 1),
    ("Twelve", 0, 0, 1),
    ("ClockDark", 1, 0, 1),
    ("StartWin", 1, 0, 1),
    ("StartHome", 0, 0, 1),
    ("StartView", 0, 0, 2),
    ("StartExpand", 0, 0, 1),
    ("StartTips", 1, 0, 1),
    ("StartPreview", 1, 0, 1),
    ("StartHistory", 1, 0, 1),
    ("StartRecent", 1, 0, 1),
    ("StartNew", 1, 0, 1),
    ("StartSearch", 1, 0, 1),
    ("StartDesk", 0, 0, 1),
    ("StartDownloads", 1, 0, 1),
    ("StartDocs", 1, 0, 1),
    ("StartPictures", 0, 0, 1),
    ("StartMusic", 0, 0, 1),
    ("StartVideos", 0, 0, 1),
    ("Columns", 5, 4, 7),
    ("Labels", 1, 0, 1),
    ("PinnedFirst", 0, 0, 1),
    ("StartSize", 100, 70, 130),
    ("AppSize", 52, 36, 62),
    ("Motion", 1, 0, 1),
    ("Duration", 245, 140, 400),
    ("StartDuration", 215, 140, 400),
    ("Hover", 7, 0, 14),
    ("Hold", 250, 175, 600),
    ("Wave", 1, 0, 1),
    ("AlignStart", 0, 0, 1),
];
pub const ROWS: &[(usize, &str, &str, &str, &str, i32)] = &[
    (
        8,
        "Island",
        "Островок",
        "Музыка, папки, задачи, календарь и окна",
        "toggle",
        1,
    ),
    (
        8,
        "IslandPosition",
        "Расположение",
        "",
        "Слева в доке|Справа|Сверху",
        1,
    ),
    (8, "ChipWidth", "Ширина в доке", "", " пкс", 4),
    (1, "", "Управление окнами", "", "", 0),
    (
        1,
        "WinControls",
        "Размещение окон",
        "Команды в меню дока и на вкладке «Окна»",
        "toggle",
        1,
    ),
    (1, "WindowGap", "Зазор между окнами", "", " пкс", 1),
    (1, "WindowSplit", "Ширина левой части", "", " %", 5),
    (8, "IslandAuto", "Открывать при наведении", "", "toggle", 1),
    (
        8,
        "IslandHide",
        "Скрывать над окнами",
        "При скрытой полосе подведите мышь к верхнему краю",
        "toggle",
        1,
    ),
    (8, "IslandDelay", "Задержка наведения", "", " мс", 10),
    (8, "IslandLeave", "Задержка закрытия", "", " мс", 20),
    (8, "IslandX", "Расположение по горизонтали", "", " %", 1),
    (8, "IslandW", "Ширина островка", "", " пкс", 2),
    (8, "IslandScale", "Размер раскрытой панели", "", " %", 5),
    (8, "IslandSpeed", "Длительность анимации", "", " мс", 5),
    (
        8,
        "IslandStart",
        "При открытии",
        "",
        "Обзор|Файлы|Задачи|Месяц|Окна",
        1,
    ),
    (
        8,
        "IslandMedia",
        "Показывать музыку",
        "Название и управление активным медиасеансом",
        "toggle",
        1,
    ),
    (
        8,
        "IslandFiles",
        "Операции с файлами",
        "Показывать ход копирования в островке",
        "toggle",
        1,
    ),
    (
        8,
        "IslandStats",
        "Нагрузка на компьютер",
        "Процессор и оперативная память",
        "toggle",
        1,
    ),
    (
        8,
        "IslandApp",
        "Активное приложение",
        "Название и меню окна на верхней полосе",
        "toggle",
        1,
    ),
    (8, "FocusTime", "Длительность фокуса", "", " мин", 1),
    (8, "BreakTime", "Короткий перерыв", "", " мин", 1),
    (8, "RestTime", "Перерыв после 4 занятий", "", " мин", 1),
    (
        8,
        "Board",
        "Карточка на рабочем столе",
        "Переносите за заголовок, меняйте размер за правый угол",
        "toggle",
        1,
    ),
    (8, "BoardX", "Положение по горизонтали", "", " %", 1),
    (8, "BoardY", "Положение по вертикали", "", " %", 1),
    (8, "BoardSize", "Масштаб карточки", "", " %", 5),
    (8, "BoardKind", "Карточка", "", "Сегодня|Фокус|Задачи", 1),
    (
        9,
        "FilesOpen",
        "Папки из дока в Pixel Files",
        "Для системного обработчика см. настройки Проводника",
        "toggle",
        1,
    ),
    (
        9,
        "FilesHome",
        "Кнопка в доке",
        "",
        "Главная|Загрузки|Документы",
        1,
    ),
    (
        9,
        "FilesColor",
        "Акцент Pixel в Проводнике",
        "",
        "toggle",
        1,
    ),
    (
        9,
        "FilesTheme",
        "Общая тема",
        "При запуске Pixel Files получает тему рабочего стола",
        "toggle",
        1,
    ),
    (
        1,
        "DockBin",
        "Корзина в доке",
        "Открывает корзину Windows",
        "toggle",
        1,
    ),
    (
        1,
        "Badges",
        "Счётчики у приложений",
        "Если число указано в заголовке окна",
        "toggle",
        1,
    ),
    (0, "Theme", "Тема", "", "Сумерки|Ночь|Светлая", 1),
    (0, "Scale", "Масштаб интерфейса", "", " %", 5),
    (0, "Opacity", "Непрозрачность панелей", "", " %", 1),
    (0, "Corner", "Скругление углов", "", " пкс", 1),
    (0, "Shadow", "Мягкие тени", "", "toggle", 1),
    (0, "", "Экран", "", "", 0),
    (1, "DockAlign", "Положение", "", "Слева|По центру|Справа", 1),
    (1, "DockSize", "Масштаб дока", "", " %", 5),
    (1, "Space", "Между значками", "", " пкс", 1),
    (1, "Bottom", "Отступ снизу", "", " пкс", 1),
    (1, "Style", "Вид значков", "", "В тон|В круге|Оригинал", 1),
    (
        1,
        "Running",
        "Запущенные приложения",
        "Показывать незакреплённые окна после разделителя",
        "toggle",
        1,
    ),
    (1, "Dots", "Индикаторы открытых окон", "", "toggle", 1),
    (1, "Live", "Миниатюры окон DWM", "", "toggle", 1),
    (1, "Hints", "Подсказки при наведении", "", "toggle", 1),
    (
        1,
        "Full",
        "Автоскрытие дока",
        "В развёрнутых окнах док уезжает через 1 с. Для возврата подведите мышь вниз.",
        "toggle",
        1,
    ),
    (1, "", "Закреплённые приложения и папки", "", "", 0),
    (
        2,
        "HideBar",
        "Скрыть верхнюю панель",
        "Шторка откроется, если подвести мышь к верхнему краю",
        "toggle",
        1,
    ),
    (2, "Side", "Сторона экрана", "", "Слева|Справа", 1),
    (
        2,
        "EdgeArea",
        "Область вызова",
        "",
        "Угол|У шторки|Весь край",
        1,
    ),
    (2, "EdgeDepth", "Порог от верхнего края", "", " пкс", 1),
    (2, "EdgeDelay", "Задержка открытия", "", " мс", 50),
    (2, "EdgeClose", "Задержка после ухода мыши", "", " мс", 50),
    (2, "", "Вид шторки", "", "", 0),
    (2, "Width", "Ширина шторки", "", " пкс", 2),
    (2, "Height", "Высота шторки", "", " пкс", 5),
    (2, "Inset", "Сдвиг от края", "", " пкс", 5),
    (2, "Top", "Отступ сверху", "", " пкс", 1),
    (2, "Media", "Плеер", "", "По сеансу|Всегда|Скрыт", 1),
    (2, "", "Регуляторы", "", "", 0),
    (
        2,
        "Level",
        "Яркость",
        "Для поддерживаемых дисплеев",
        "toggle",
        1,
    ),
    (2, "Sound", "Громкость", "", "toggle", 1),
    (2, "", "Верхняя панель", "", "", 0),
    (
        2,
        "ReserveTop",
        "Оставлять место для верхней панели",
        "Windows разворачивает окна ниже панели",
        "toggle",
        1,
    ),
    (2, "BarHeight", "Высота панели", "", " пкс", 1),
    (
        2,
        "BarAuto",
        "Скрывать при наложении на окно",
        "Если приложение занимает верхний край экрана",
        "toggle",
        1,
    ),
    (2, "BarDate", "День недели и дата", "", "toggle", 1),
    (2, "BarKeys", "Раскладка клавиатуры", "", "toggle", 1),
    (2, "BarAudio", "Состояние звука", "", "toggle", 1),
    (2, "StatusTime", "Время", "", "toggle", 1),
    (2, "Network", "Сеть", "", "toggle", 1),
    (2, "Power", "Питание и заряд", "", "toggle", 1),
    (
        3,
        "Clock",
        "Часы на рабочем столе",
        "Пропускают клики к значкам Windows",
        "toggle",
        1,
    ),
    (3, "ClockStyle", "Циферблат", "", "Цветок|Круг|Цифры", 1),
    (3, "ClockSize", "Размер часов", "", " %", 5),
    (3, "ClockX", "Положение по горизонтали", "", " %", 1),
    (3, "ClockY", "Положение по вертикали", "", " %", 1),
    (3, "ClockDark", "Тёмный циферблат", "", "toggle", 1),
    (3, "Date", "Строка с датой", "", "toggle", 1),
    (3, "Seconds", "Секундная точка", "", "toggle", 1),
    (
        3,
        "Twelve",
        "12-часовой формат",
        "Также меняет время в шторке и в строке статуса",
        "toggle",
        1,
    ),
    (
        4,
        "StartWin",
        "Открывать «Пуск» Pixel клавишей Win",
        "Одиночное нажатие. Сочетания остаются в Windows",
        "toggle",
        1,
    ),
    (
        4,
        "StartHome",
        "При открытии",
        "",
        "Главная|Все приложения",
        1,
    ),
    (
        4,
        "StartView",
        "Все приложения",
        "",
        "Сетка|Список|Категории",
        1,
    ),
    (
        4,
        "StartExpand",
        "Все закрепления на главной",
        "Разворачивать больше двух рядов",
        "toggle",
        1,
    ),
    (
        4,
        "StartPreview",
        "Приложения на главной",
        "Показывать каталог под закреплениями",
        "toggle",
        1,
    ),
    (4, "StartTips", "Раздел «Рекомендуем»", "", "toggle", 1),
    (
        4,
        "StartHistory",
        "Частые приложения",
        "Только запуски через Pixel. Отключение очищает счётчики",
        "toggle",
        1,
    ),
    (
        4,
        "StartRecent",
        "Недавние файлы",
        "Из списка недавних документов Windows",
        "toggle",
        1,
    ),
    (
        4,
        "StartNew",
        "Недавно добавленные",
        "Новые приложения с момента первого запуска 5.1",
        "toggle",
        1,
    ),
    (
        4,
        "StartSearch",
        "Поиск в личных папках",
        "Имена в шести стандартных папках, без индексации",
        "toggle",
        1,
    ),
    (4, "Columns", "Колонки в сетке", "", "", 1),
    (4, "AppSize", "Размер значков", "", " пкс", 1),
    (4, "StartSize", "Масштаб меню", "", " %", 5),
    (4, "Labels", "Подписи приложений", "", "toggle", 1),
    (
        4,
        "PinnedFirst",
        "Закреплённые в начале списка",
        "",
        "toggle",
        1,
    ),
    (
        4,
        "AlignStart",
        "Открывать у кнопки «Пуск»",
        "Если отключено, меню появится по центру",
        "toggle",
        1,
    ),
    (
        5,
        "Motion",
        "Анимации интерфейса",
        "Учитывают параметры специальных возможностей Windows",
        "toggle",
        1,
    ),
    (
        4,
        "StartDesk",
        "Рабочий стол",
        "В нижней панели «Пуска»",
        "toggle",
        1,
    ),
    (
        4,
        "StartDownloads",
        "Загрузки",
        "В нижней панели «Пуска»",
        "toggle",
        1,
    ),
    (
        4,
        "StartDocs",
        "Документы",
        "В нижней панели «Пуска»",
        "toggle",
        1,
    ),
    (
        4,
        "StartPictures",
        "Изображения",
        "В нижней панели «Пуска»",
        "toggle",
        1,
    ),
    (
        4,
        "StartMusic",
        "Музыка",
        "В нижней панели «Пуска»",
        "toggle",
        1,
    ),
    (
        4,
        "StartVideos",
        "Видео",
        "В нижней панели «Пуска»",
        "toggle",
        1,
    ),
    (5, "Duration", "Движение шторки", "", " мс", 5),
    (5, "StartDuration", "Движение «Пуска»", "", " мс", 5),
    (5, "Hover", "Увеличение при наведении", "", " %", 1),
    (5, "Hold", "Удержание для переноса", "", " мс", 25),
    (
        5,
        "Wave",
        "Волна в плеере",
        "Только во время воспроизведения",
        "toggle",
        1,
    ),
];
pub const TILES: &[(&str, u32, &str, i32)] = &[
    ("Интернет", 0xE701, "network-status", 2),
    ("Bluetooth", 0xE702, "bluetooth", 2),
    ("Обмен", 0xE72D, "crossdevice", 2),
    ("Режимы", 0xE7ED, "quiethours", 2),
    ("Тёмная тема", 0xE793, "theme", 2),
    ("В самолёте", 0xE709, "network-airplanemode", 1),
    ("Ночной свет", 0xE708, "nightlight", 1),
    ("Питание", 0xE945, "powersleep", 1),
    ("Снимок", 0xE722, "snip", 1),
    ("Микрофон", 0xE720, "privacy-microphone", 1),
    ("Проекция", 0xEBC6, "project", 1),
    ("Звук", 0xE767, "sound", 2),
    ("Клавиатура", 0xE765, "typing", 2),
    ("Точка доступа", 0xE88A, "network-mobilehotspot", 1),
    ("Экран", 0xE7F8, "display", 1),
    ("Концентрация", 0xE916, "quiethours", 1),
    ("Блокировка", 0xE72E, "lockscreen", 1),
    ("Цвета", 0xE790, "colors", 1),
    ("Шрифт", 0xE8D2, "easeofaccess-display", 1),
    ("Уведомления", 0xE7F4, "notifications", 1),
    ("Приложения", 0xE71D, "appsfeatures", 1),
    ("Время", 0xE823, "dateandtime", 1),
    ("Мышь", 0xE962, "mousetouchpad", 1),
    ("Память", 0xEDA2, "storagesense", 1),
    ("Рабочий стол", 0xE770, "multitasking", 1),
    ("VPN", 0xE705, "network-vpn", 1),
];
pub const LAYOUT: &str =
    "0w,1w,2w,3w,4w,5s,6s,7s,8s,9s,10s,11w,12w,13s,14s,15s,16s,17s,18s,19s,20s";
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    // Pixel.settings, Pixel.pins and Pixel.Start used to share Pixel.<pid>.tmp.
    // A stale file from a crash (or a concurrent writer) blocked all three.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (tmp, mut f) = (0..32)
        .find_map(|_| {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(
                ".{}.{}.tmp",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let tmp = std::path::PathBuf::from(name);
            match fs::File::create_new(&tmp) {
                Ok(file) => Some(Ok((tmp, file))),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e)),
            }
        })
        .unwrap_or_else(|| Err(io::ErrorKind::AlreadyExists.into()))?;
    let r = (|| {
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = fs::remove_file(tmp);
    }
    r
}
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub values: BTreeMap<String, i32>,
    pub accent: u32,
    pub screen: String,
    pub layout: String,
    pub pins: Vec<String>,
    pub other: Vec<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            values: BOUNDS
                .iter()
                .map(|(k, v, ..)| (k.to_string(), *v))
                .collect(),
            accent: 0xffd8bcfc,
            screen: String::new(),
            layout: LAYOUT.into(),
            pins: vec![],
            other: vec![],
        }
    }
}
impl Config {
    pub fn p(&self, key: &str) -> i32 {
        self.values.get(key).copied().unwrap_or(0)
    }
    pub fn on(&self, key: &str) -> bool {
        self.p(key) > 0
    }
    pub fn set(&mut self, key: &str, v: i32) {
        if let Some(&(_, _, lo, hi)) = BOUNDS.iter().find(|a| a.0 == key) {
            self.values.insert(key.into(), v.clamp(lo, hi));
        }
    }
    pub fn tiles(&self) -> Vec<(usize, crate::layout::Tile)> {
        parse_tiles(&self.layout).unwrap_or_else(|| parse_tiles(LAYOUT).unwrap())
    }
    pub fn parse(raw: &str, appearance: bool) -> Option<Self> {
        let mut c = Self::default();
        let mut lines = raw.trim_start_matches('\u{feff}').lines();
        let header = lines.next()?;
        if if appearance {
            !matches!(header, "Pixel Desktop 2" | "Pixel Launcher 2")
        } else {
            header != "Pixel 1"
        } {
            return None;
        }
        for line in lines {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            match k {
                "accent" if v.starts_with('#') && v.len() == 7 => {
                    c.accent = 0xff000000 | u32::from_str_radix(&v[1..], 16).ok()?
                }
                "screen" => c.screen = v.into(),
                "layout" => {
                    parse_tiles(v)?;
                    c.layout = v.into()
                }
                "pin" if !appearance && !v.is_empty() => c.pins.push(v.into()),
                "pin" => {}
                "zoom" => c.set("Scale", v.parse().ok()?),
                "inset" => c.set("Inset", v.parse().ok()?),
                "clock" => c.set("Clock", (v == "on") as i32),
                _ if c.values.contains_key(k) => c.set(k, v.parse().ok()?),
                _ if !appearance => c.other.push(line.into()),
                _ => {}
            }
        }
        Some(c)
    }
    pub fn serialize(&self, appearance: bool) -> String {
        let mut lines = if appearance {
            vec!["Pixel Launcher 2".to_owned()]
        } else {
            vec![
                "Pixel 1".into(),
                format!("zoom={}", self.p("Scale")),
                format!("screen={}", self.screen),
                format!("clock={}", if self.on("Clock") { "on" } else { "off" }),
                format!("inset={}", self.p("Inset")),
            ]
        };
        lines.push(format!("layout={}", self.layout));
        lines.push(format!("accent=#{:06X}", self.accent & 0xffffff));
        if appearance {
            lines.push("screen=".to_string());
        }
        for &(k, ..) in BOUNDS {
            lines.push(format!("{k}={}", self.p(k)));
        }
        if !appearance {
            lines.extend(self.other.iter().cloned());
            lines.extend(self.pins.iter().map(|v| format!("pin={v}")));
        }
        format!("\u{feff}{}\r\n", lines.join("\r\n"))
    }
}
pub fn parse_tiles(s: &str) -> Option<Vec<(usize, crate::layout::Tile)>> {
    let mut out = vec![];
    for t in s.split(',') {
        let (id, w, h, at) = if t.ends_with(['s', 'w']) {
            (
                t[..t.len() - 1].parse::<usize>().ok()?,
                if t.ends_with('w') { 2 } else { 1 },
                1,
                -1,
            )
        } else {
            let a: Vec<i32> = t
                .split(':')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            if a.len() != 4 || !(0..=512).contains(&a[3]) || a[3] % 4 + a[1].clamp(-10, 10) > 4 {
                return None;
            }
            (a[0] as usize, a[1], a[2], a[3])
        };
        if id >= TILES.len()
            || out.iter().any(|(i, _)| *i == id)
            || !(1..=4).contains(&w)
            || !(1..=2).contains(&h)
        {
            return None;
        }
        out.push((id, crate::layout::Tile { w, h, at }));
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_roundtrip() {
        let mut c = Config::default();
        c.pins.push("dir|C:\\Тест".into());
        c.set("StartDuration", 205);
        c.other.push("future=on".into());
        assert_eq!(Config::parse(&c.serialize(false), false).unwrap(), c);
        assert!(!c.serialize(true).contains("pin="));
        assert_eq!(TILES.len(), 26);
        assert_eq!(c.tiles().len(), 21);
    }
}
#[cfg(test)]
#[test]
fn starter_profile_is_public_and_matches_factory_settings() {
    let raw = include_str!("../Default.pixel");
    assert_eq!(Config::parse(raw, true), Some(Config::default()));
    assert!(!raw.contains("pin=") && !raw.contains(r"\") && !raw.contains("://"));
    let old = raw.replacen("Pixel Launcher 2", "Pixel Desktop 2", 1);
    assert_eq!(Config::parse(&old, true), Some(Config::default()));
}

// Keep the ordered dock list independently of appearance, the shell catalog
// and Start pins. An explicitly empty dock is also a valid saved state.
pub fn read_pins(dir: &Path) -> Option<Vec<String>> {
    let s = fs::read_to_string(dir.join("Pixel.pins")).ok()?;
    let mut lines = s.lines();
    if lines.next() != Some("Pixel Dock 1") {
        return None;
    }
    let mut out = vec![];
    for line in lines {
        let id = line.strip_prefix("pin=")?;
        if id.is_empty() || id.contains(['\0', '\r', '\n']) {
            return None;
        }
        if !out.iter().any(|v| v == id) {
            out.push(id.to_owned());
        }
    }
    Some(out)
}
pub fn write_pins(dir: &Path, pins: &[String]) -> io::Result<()> {
    let mut data = String::from("Pixel Dock 1\n");
    for id in pins {
        if id.is_empty() || id.contains(['\0', '\r', '\n']) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        data.push_str("pin=");
        data.push_str(id);
        data.push('\n');
    }
    write(&dir.join("Pixel.pins"), data.as_bytes())
}
#[cfg(test)]
#[test]
fn restore_pinned_order() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(format!("out-pins-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let leftover = root.join(format!("Pixel.{}.tmp", std::process::id()));
    fs::write(&leftover, b"old").unwrap();
    let list = ["Chrome", "dir|C:\\Тест=01", "Pixel.Files"].map(String::from);
    write_pins(&root, &list).unwrap();
    assert_eq!(read_pins(&root).unwrap(), list);
    write_pins(&root, &[]).unwrap();
    assert!(read_pins(&root).unwrap().is_empty());
    fs::remove_file(root.join("Pixel.pins")).unwrap();
    assert_eq!(fs::read(&leftover).unwrap(), b"old");
    fs::remove_file(leftover).unwrap();
    fs::remove_dir(root).unwrap();
}
