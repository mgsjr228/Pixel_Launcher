Pixel Desktop 5.0

Windows 10/11 · x64 · Rust · Material You

RU (#ru) | EN (#en)

RU

Pixel Desktop — лёгкий нативный лаунчер для Windows, вдохновлённый интерфейсом Google Pixel и дизайном Material You. Он объединяет док-бар, панель быстрых настроек, интерактивный островок и файловый менеджер в одном приложении.

Проект написан на Rust с использованием Win32 и GDI+. Основные цели — высокая отзывчивость, низкое потребление оперативной памяти и плавные анимации без лишней нагрузки на систему.

Возможности
- Док-бар: закрепление приложений, переключение между окнами, автоматическое скрытие и плавные анимации.
- Шторка: настраиваемая верхняя панель, быстрые настройки, управление звуком и медиаплеер.
- Dynamic Island: управление музыкой, таймер фокусировки, мониторинг процессора и памяти, задачи и управление окнами.
- Pixel Files: встроенный файловый менеджер с вкладками, поиском по текущей папке, избранным и операциями с файлами.
- Оформление: темы, цвета, настройки размеров, расположения и анимаций.
- Интеграция с Windows: штатные обои и Проводник по умолчанию сохраняются; замена панели задач включается отдельно и обратима.
- Обновления: проверка подписанных пакетов после настройки репозитория и публикации соответствующего релиза.
Установка
1. Откройте раздел Releases репозитория и скачайте Pixel Desktop Setup.exe, если установщик уже опубликован.
2. Завершите предыдущую версию Pixel Desktop, если она запущена.
3. Запустите установщик, затем откройте Pixel Desktop с рабочего стола.
Windows 10 или 11 (64-разрядная версия). Некоторые функции зависят от возможностей оборудования и Windows. Текущая сборка EXE не имеет подписи Authenticode.



EN



Pixel Desktop is a lightweight native Windows launcher inspired by Google Pixel and Material You. It brings together a dock, quick settings shade, interactive Dynamic Island, and file manager in one application.

Built in Rust using Win32 and GDI+, the project focuses on responsiveness, low memory usage, and smooth animations without unnecessary system overhead.

Features
- Dock: pinned apps, window switching, auto-hide, and smooth animations.
- Quick settings: customizable top bar, quick controls, volume adjustment, and media controls.
- Dynamic Island: media controls, focus timer, CPU and memory monitoring, tasks, and window management.
- Pixel Files: integrated file manager with tabs, current-folder search, favorites, and file operations.
- Customization: themes, colors, sizes, positioning, and animation settings.
- Windows integration: preserves the existing wallpaper and default File Explorer behavior; replacing the taskbar is optional and reversible.
- Updates: signed update package checks once a repository is configured and a compatible release is published.
Installation
1. Open the repository's Releases section and download Pixel Desktop Setup.exe if the installer has been published.
2. Exit any previous running version of Pixel Desktop.
3. Run the installer, then open Pixel Desktop from your desktop.
Requires 64-bit Windows 10 or 11. Some features depend on hardware and Windows capabilities. The current executable is not Authenticode-signed.

Build from source

Install Rust stable (x86_64-pc-windows-msvc), MSVC Build Tools, and the Windows SDK. From the project root, run in PowerShell:
