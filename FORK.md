# WinRust fork (moseszz007/winrust-fork)

Это форк [Lemxy/WinRust](https://github.com/Lemxy/WinRust), лицензия MIT OR Apache-2.0.
Оригинал — © Lemxy и участники; тексты лицензий (`LICENSE-MIT`, `LICENSE-APACHE`) и упоминание
авторства сохраняются.

Форк ставится **вместо** WinRust: те же каталоги (`%ProgramFiles%\WinRust`,
`%ProgramData%\WinRust`), то же имя задачи `WinRust-update`, та же запись в «Установленных
приложениях». Поэтому ставить его поверх уже установленного оригинала нужно через установщик
форка (Express/Update), а не рядом.

## Свой канал обновлений

Отличия от апстрима:

- `src/update/mod.rs`: `BASE` → `https://github.com/moseszz007/winrust-fork/releases`.
- `update-key.pub` — публичный ключ форка. Приватный ключ лежит **вне репозитория**:
  `%USERPROFILE%\.winrust\update-signing.key` (создаётся `winrust-sign keygen <public out>`).
  Его нельзя коммитить и нельзя терять: без него уже установленные копии перестанут
  обновляться автоматически (понадобится новый установщик с новым публичным ключом).
- `scripts/publish.ps1`, `scripts/release.ps1` — проверяют/публикуют в `moseszz007/winrust-fork`.

Репозиторий форка: <https://github.com/moseszz007/winrust-fork>, релизы — оттуда же. Приватный ключ
подписи манифеста лежит вне репозитория (см. выше); без него автообновление установленных копий
перестанет работать.

## Сборка (Windows 10/11 x64)

Нужны Rust 1.85+ (MSVC) и Visual C++ Build Tools. `link.exe` должен быть в окружении —
запускать из «x64 Native Tools Command Prompt» либо после `vcvars64.bat`:

```bat
call "C:\Program Files (x86)\Microsoft Visual Studio\2019\BuildTools\VC\Auxiliary\Build\vcvars64.bat"
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

Результат: `target\release\plugin-launcher.exe` (внутри все плагины). Промежуточные
`payload\*.exe` в git не попадают (`.gitignore`).

Проверки:

```bat
cargo test -p topbar
cargo test --workspace          :: нужен payload\ (сначала build-all/build-plugins)
```

## Выпуск релиза

1. Поднять версию в `Cargo.toml` (её показывает установщик и сравнивает автообновление).
2. Собрать `WinRust.exe`.
3. Собрать `manifest.txt` (`version vX.Y.Z`, sha256 для `WinRust.exe`), подписать
   `winrust-sign sign manifest.txt manifest.sig`.
4. Загрузить ассеты в GitHub Release репозитория форка (`gh release create vX.Y.Z ... --repo moseszz007/winrust-fork`).

`scripts\release.ps1 vX.Y.Z` делает шаги 1–4 автоматически (нужен `gh` и приватный ключ).

## Синхронизация с апстримом

```
git remote -v           # origin = moseszz007/winrust-fork, upstream = Lemxy/WinRust
git fetch upstream
git merge upstream/main
```

Держите свои изменения небольшими и по возможности отправляйте их в апстрим отдельными
PR — так конфликтов при мерже будет меньше.

## Что уже изменено в форке

- Мышь снова работает на кнопках-«чипах» в настройках панели (`Положение и размер`,
  «Значки», «Текст», край панели, прозрачность): область строки больше не перекрывает
  кнопки (апстрим: issue #414 / PR #417).
- `Кнопки на панели → Иконка Пуска`: оригинальный логотип Windows 11 (синий, по умолчанию),
  Windows 10 (четыре цвета) или цвет темы.
- `Окна и уведомления → Кружки с числом уведомлений на кнопках`: красный кружок с числом
  непрочитанных уведомлений приложения. Windows не отдаёт чужие taskbar-бейджи, поэтому
  число берётся из Центра уведомлений (`UserNotificationListener`), совпадение по
  AppUserModelID окна/процесса. Нужно разрешение Windows на доступ к уведомлениям.
- Иконки Store/MSIX-приложений: берутся по app id через `shell:AppsFolder`, если exe внутри
  пакета без встроенной иконки (апстрим: PR #421).
