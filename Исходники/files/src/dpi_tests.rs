use crate::{
    data::{File, Place},
    model::{App, Modal, Tab},
    paint::{self, Canvas},
    win::Rect,
};
use std::time::Instant;
#[test]
fn files_frames() {
    assert!(paint::init());
    let out = std::env::var_os("PIXEL_PROOFS").map(std::path::PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap();
    }
    let r = Rect::new(0, 0, 1040, 636);
    let mut a = App::new(0, r, 1., None, None, Instant::now());
    a.tabs.push(Tab {
        path: Some(r"C:\Проекты\Работа".into()),
        ..Default::default()
    });
    a.tab = 1;
    a.accent = 0xffd8bcfc;
    for (i, &(name, icon)) in [
        ("Рабочий стол", 0xe7f4),
        ("Загрузки", 0xe896),
        ("Документы", 0xe8a5),
        ("Изображения", 0xeb9f),
        ("Музыка", 0xe8d6),
        ("Видео", 0xe714),
    ]
    .iter()
    .enumerate()
    {
        a.places.push(Place {
            path: format!("C:\\{name}").into(),
            name: name.into(),
            icon,
            kind: i,
            space: None,
        });
    }
    for (i, name) in [
        "Дизайн",
        "Исходники",
        "Снимки экрана",
        "Черновики",
        "Апрельский отчёт.pdf",
        "Длинное название документа для проверки сокращения имени файла.txt",
        "Обложка.png",
        "Презентация.pptx",
        "Расписание.xlsx",
        "Стиль и типографика.docx",
        "Тестовая сборка.zip",
        "README.md",
        "Pixel.rs",
    ]
    .into_iter()
    .enumerate()
    {
        a.files.push(File {
            os: name.into(),
            name: name.to_owned(),
            lower: name.to_lowercase(),
            dir: i < 4,
            link: false,
            bytes: 123456 * (i as u64 + 1),
            stamp: 134090820000000000,
        });
    }
    a.count = a.files.len();
    a.loaded = true;
    a.list = (0..a.count).collect();
    a.sel.insert(1);
    for scale in [100, 125, 150, 200] {
        a.k = scale as f32 / 100.;
        for i in 0..3 {
            a.modal = (i == 2).then_some(Modal::Settings);
            a.tabs[1].grid = i == 1;
            a.prefs.dark = i != 1;
            let mut c = Canvas::new(a.w, a.ht, a.k);
            a.draw(&mut c, r);
            assert_eq!((c.w, c.h), (a.w * scale / 100, a.ht * scale / 100));
            if let Some(dir) = &out {
                assert!(c.png(&dir.join(format!(
                    "{}-{scale}.png",
                    ["files", "tiles", "preferences"][i]
                ))));
            }
            assert_eq!(crate::typography::fallbacks(), 0, "files {i} at {scale}");
        }
    }
}
