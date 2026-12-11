# Arke как «Файлы»

Arke — файловый менеджер WinRust (upstream: [Koimsurai/Arke](https://github.com/Koimsurai/Arke), AGPL-3.0). В этой сборке он выглядит как «Файлы» с иконкой Проводника Windows.

## Что изменено

В исходниках Arke **v0.12.3**:

- `crates/app/assets/brand/arke-small.svg` — маленький логотип в заголовке окна: теперь жёлтая папка Проводника.
- `crates/app/assets/brand/arke.svg` — большой логотип (About/заставка): та же папка.
- `crates/app/assets/brand/arke-32.png`, `arke-96.png`, `arke.ico` — иконки приложения: папка Проводника.
- `crates/app/src/explorer/navigation.rs`, `folder_title()`: заголовок вкладки без папки — `"Файлы"` вместо `"Arke"`.

Сборка сделана с `ARKE_RELEASES_REPO=disabled`, чтобы встроенная проверка обновлений Arke не заменила брендированный exe.

## Как собрать

```powershell
git clone https://github.com/Koimsurai/Arke.git
cd Arke
git checkout v0.12.3
# скопировать файлы из docs/arke-brand в crates/app/assets/brand
# в navigation.rs заменить None => "Arke".into() на None => "Файлы".into()
call "F:\VS2022\VC\Auxiliary\Build\vcvars64.bat"
$env:ARKE_RELEASES_REPO = "disabled"
cargo build --release --bin arke
```

Готовый exe — `target\release\arke.exe`. Перед заменой установленного:

```powershell
Stop-Process -Name arke -Force
Copy-Item "C:\Program Files\Arke\arke.exe" "C:\Program Files\Arke\arke.exe.orig"
Copy-Item ".\target\release\arke.exe" "C:\Program Files\Arke\arke.exe" -Force
Set-Content "C:\Program Files\Arke\files-brand.txt" "branded build: Файлы"
```

Сборка занимает около 14 минут (GPUI и зависимости), инкрементальная — быстрее.

## Обновления

- `plugins/topbar/src/arke.rs` проверяет `C:\Program Files\Arke\files-brand.txt` и **не** скачивает upstream-обновление, пока маркер на месте. Это защищает брендированный exe от замены.
- Встроенная проверка обновлений Arke отключена при сборке (`ARKE_RELEASES_REPO=disabled`).
- Оригинальный exe лежит в `C:\Program Files\Arke\arke.exe.orig`; чтобы вернуться к upstream, удалите `files-brand.txt` и верните `.orig` на место.

## Заголовок и иконка в Windows

Даже у обычной сборки Arke панель WinRust переименовывает окно в `… - Файлы` и ставит иконку Проводника (`arke_skin` в `plugins/topbar/src/main.rs`) — это видно в заголовке окна, на панели задач и в Alt+Tab. Ярлыки «Пуск» и рабочего стола переименованы в `Файлы.lnk`, их иконка указывает на `%windir%\explorer.exe,0`.

## Ограничение

Внутренние тексты Arke (About, Settings, некоторые сообщения) по-прежнему могут говорить «Arke»: это строки в исходниках/i18n, их можно заменить и пересобрать тем же способом. Видимое имя окна, панель задач, «Пуск», логотип и иконка приложения — «Файлы».

Arke распространяется под AGPL-3.0. Изменённая сборка используется локально; исходники и лицензия — в upstream-репозитории.
