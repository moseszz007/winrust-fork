# PecoFence: что взято из исходников (v0.5.6, Apache-2.0)

Изучен <https://github.com/DayuanJiang/PecoFence> (Rust, Direct2D + Windows.UI.Composition,
«стеклянные» панели-фенсы на рабочем столе). Ниже — дизайн-система и приёмы, которые
применимы к WinRust (topbar / меню «Пуск») для сочетания с Windows 11.

## Архитектура (crates/)

- `render` — слой отрисовки: Direct2D-поверхность на каждый визуал (`Panel` =
  `CompositionDrawingSurface` + `SpriteVisual`), `Windows.UI.Composition`-анимации,
  `backdrop` (Mica/Acrylic: размытие 30–36 DIP, tint, chroma), `liquid_glass`, `theme`,
  `motion`, `text` (кэш раскладки подписей), `fence_chrome` (вся отрисовка фенса).
- `core` — модель, конфиг, правила, геометрия; `platform` — Win32/shell; `app` — окна и ввод;
  `ipc` + `cli` — управление работающим приложением по named pipe; `shellhost` — расширения
  контекстного меню в отдельном процессе (падение расширения не роняет приложение).
- Вывод для WinRust: анимации в окне — по возможности compositor-side (D2D/DComp), а не
  перерисовкой GDI каждый кадр; тяжёлые оболочки (контекстные меню) — в отдельный процесс.

## Fluent-токены (`theme.rs`: `Theme::dark()` / `Theme::light()`)

| Токен | Dark | Light | Назначение |
|---|---|---|---|
| solid_fill | #1B252C @ 95% | #F4F7F8 @ 95% | непрозрачная подложка без обоев |
| layer_fill | #314048 @ 30% | #FFFFFF @ 50% | слой над Mica/Acrylic |
| glass_layer_fill | #FFFFFF @ 3.5% | #FFFFFF @ 25% | тонкий слой над Acrylic |
| glass_rim_top | #D9ECF5 @ 28% | #FFFFFF @ 69% | верхняя кромка «стекла» |
| glass_rim_bottom | #D9ECF5 @ 4% | #234253 @ 14% | нижняя кромка |
| stroke | #D9ECF5 @ 12.5% | #234253 @ 10% | 1 px обводка (hairline) |
| text_primary | #FFFFFF @ 100% | #000000 @ 89% | основной текст |
| text_secondary | #FFFFFF @ 77% | #000000 @ 62% | вторичный текст |
| text_tertiary | #FFFFFF @ 53% | #000000 @ 45% | третичный (счётчики) |
| subtle_hover | #FFFFFF @ 5.9% | #000000 @ 3.5% | hover заливка |
| subtle_pressed | #FFFFFF @ 3.9% | #000000 @ 2.4% | pressed заливка |
| selection_fill | #60CDFF @ 20% | #005FB8 @ 16% | выделенный элемент |
| selection_stroke | #60CDFF @ 40% | #005FB8 @ 40% | обводка выделенного |
| selection_*_inactive | #FFFFFF @ 12% / 18% | #000000 @ 7% / 12% | выделение в неактивном окне |
| focus_outer / inner | #FFF 100% / #000 @ 70% | #000 89% / #FFF @ 70% | кольцо фокуса: 2 px снаружи + 1 px внутри |
| accent | #60CDFF | #005FB8 | акцент Fluent (текст на тёмном/светлом) |
| tab_active_fill | #DEEEF6 @ 14% | #FFFFFF @ 60% | активная вкладка |
| drop_highlight | #60CDFF @ 8% | #005FB8 @ 8% | подсветка при перетаскивании |
| corner_radius | 8 DIP | 8 DIP | радиус окна Win11 (Liquid Glass — 16) |
| title_height | 36 DIP | 36 DIP | высота заголовка |

Материалы (`backdrop.rs`): Mica dark — tint #202020 @ 80%, blur 36 DIP; Acrylic dark — tint
#2C2C2C @ 6%, blur 30 DIP, chroma 0.85; светлые — #F3F3F3 @ 50% и #FCFCFC @ 0%.

## Стекло (`fence_chrome.rs`, `draw_plate`)

1. Материал (размытые обои / Mica / Acrylic) → слой `layer_fill` → opacity-вуаль → tint-wash 22%.
2. Статичный блик: линейный градиент `rim_top @ 16%` (верх) → прозрачный (48%) → `rim_bottom @ 12%` (низ).
3. Одна кромка 1 device-pixel, подсвеченная сверху-слева: градиент по диагонали
   `rim_top` (0) → микс `rim_top/rim_bottom` (55%) → `rim_bottom` (100%), snapped к сетке DPI.
4. Halo/тень текста только там, где текст лежит прямо на обоях (Liquid Glass): 4-сторонний
   контур 0.75 DIP; мягкая тень 2 DIP blur / 1 DIP offset — по необходимости.

## Контраст и читаемость (`theme.rs`)

- WCA-контраст: secondary-текст ≥ 4.5:1, tertiary ≥ 3:1 к фактической подложке.
- `quiet_ink`: вторичный/третичный цвет ослабляется к primary не более чем на 60%/45% пути,
  чтобы на пёстрых обоях текст оставался читаемым, но не становился primary.
- Гистерезис выбора тёмного/светлого текста (6 ступеней) — подпись не мигает при движении.
- Двухцветный focus ring (2 px наружу + 1 px внутрь) читается на любом фоне.

## Движение (`motion.rs`)

- Длительности WinUI: **83 мс** (hover-фейды, тултипы), **167 мс** (малые перемещения,
  выходы, схлопывание), **250 мс** (средние перемещения, появления), **333 мс** (крупные
  появления / WinUI Expander).
- Кривые (cubic-bezier): Decelerate `(0,0,0,1)` — появления; Accelerate `(1,0,1,1)` — уходы;
  Point-to-point `(0.55,0.55,0,1)` — перемещение значения из одной позиции в другую
  (скролл, reorder); Collapse `(1,1,0,1)` — сворачивание.
- Скролл: WinUI ScrollPresenter — `5 мс на пиксель`, clamp 50…1000 мс, кривая point-to-point.
- Два движка: compositor-анимации свойств `Visual` (Opacity/Offset/Size/Scale — на потоке DWM,
  ноль работы процесса) и клиентские tween для значений, растеризуемых внутри поверхности
  (hover, скролл списка). Всё уважает «Эффекты анимации» Windows (`SPI_GETCLIENTAREAANIMATION`).
- Кнопки/уведомления: hover/pressed переходы 83 мс; кнопка 32 DIP, заголовок Body Strong 14,
  текст Body 14; размеры по Windows 11 toast (360 DIP).

## Типографика и подписи (`theme.rs`, `text.rs`)

- Segoe UI Variable (Win11) с оптическими размерами: display / text / small; иконки —
  Segoe Fluent Icons (Win10 — Segoe MDL2 Assets).
- Подписи плиток: системный шрифт подписей иконок (SPI_GETICONTITLELOGFONT, учитывает
  «Размер текста» в спец. возможностях), 12 DIP, до 2 строк с многоточием; боковые поля 8 DIP.
- Кэш раскладки текста (TextLayout) — при скролле/ховере строки не пересчитываются заново.

## Что внедрено в WinRust

1. Плагин `pecofence` — необязательный, только по выбору (в экспресс-установку не входит):
   `scripts/fetch-pecofence.ps1` скачивает portable ZIP v0.5.6 с проверкой sha256 в `payload\`;
   строки `payload.txt` с `@payload/...` не копируются сборщиком (файлы уже там);
   `src/install/fences.rs` ставит семь файлов в `Program Files\PecoFence` и делает ярлык
   «PecoFence» в меню «Пуск»; удаление гасит процессы и стирает папку (значки Windows
   возвращает watchdog), раскладка в `%APPDATA%\PecoFence` остаётся.
2. Общие токены — `common/src/fluent.rs` (`winrust_common::fluent`): радиусы 8/4 DIP,
   hairline 1 px, кромка 28%/5%, блик 16%, hover 6% / pressed 4%, выделение 20% + обводка 40%,
   focus ring 2+1, длительности 83/167/250/333 мс, кривые decelerate / accelerate /
   point-to-point / collapse (cubic-bezier), скролл `scroll_ms` = 5 мс/px, clamp 50…1000 мс.
   Тесты: `cargo test -p winrust-common`.
3. `topbar` целиком на этих токенах: кромка-градиент и радиус 8 у всех флайаутов
   (Quick, Wi‑Fi, календарь, меню панели, микшер, устройства вывода, батареи, погода, «Пуск»),
   hover/выделение/обводка и focus ring 2+1 в «Пуске», блик пластины, скролл списка по правилу
   5 мс/px; tray-flyout, tooltip и Alt+Tab — радиус 8; stagger 16 мс, появление 250 мс,
   малые появления 167 мс, hover 83 мс, press 333 мс, панель 333/167 мс.
   Проверка: `cargo test -p topbar` (91 тест).

## Что дальше

Сделано с момента первой записи (v0.9.63–v0.9.64): общий `plate()` и `focus_ring()` в topbar, кольцо фокуса и стрелки/Enter в списке Wi‑Fi,
индикатор прокрутки в «Пуске», нижняя граница контраста для `pal().dim` (WCAG 3:1), уважение «Эффектов анимации» Windows,
скролл 1.2 мс/px вместо долгого догона, штатная остановка PecoFence при установке/удалении плагина.

Осталось:

- Перенос токенов в `rtaskmgr-win32` и `rust-settings` (nwg): радиусы, hover, длительности, focus ring.
- `quiet_ink` и гистерезис выбора тона PecoFence (у нас пока только фиксированный минимум контраста), а также
  4.5:1 для вторичного текста — сейчас гарантируется только 3:1.
- compositor-анимации (D2D/DComp) вместо покадровой перерисовки GDI — как в PecoFence `render`; плюс кэш раскладки
  текста (у PecoFence TextLayout-кэш), которого у нас нет.
- Тяжёлые оболочки (контекстные меню) — в отдельный процесс, как `shellhost` PecoFence.
- Live DPI: `SCALE` считается один раз при старте, `WM_DPICHANGED` не обрабатывается.
- Использование функций PecoFence из WinRust: пункты «Фенсы» в меню панели и команды `pecofence-cli` в поиске.
