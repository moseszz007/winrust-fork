# Конфигурация меню «Пуск»

Файл: `%APPDATA%\topbar-start.json`. Создаётся автоматически при первом открытии «Пуска» из старых
`topbar-start.txt` (по одному пути на строку) и `topbar-start-view.txt` (`apps` или `categories`).
Старые файлы не удаляются; `topbar-start.txt` остаётся зеркалом пинов, поэтому «Добавить в Пуск»
из `rs-launcher` продолжает работать — добавленные там строки вливаются в JSON при следующем открытии.

Конфиг читается при каждом открытии «Пуска»: правки применяются со следующего открытия, перезапуск панели не нужен.
Неизвестные поля игнорируются, отсутствующие берут значения по умолчанию.

## Полный пример

```json
{
  "version": 1,
  "pins": [
    { "kind": "app", "path": "C:\\Users\\user\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Файлы.lnk", "label": null, "icon": null },
    { "kind": "app", "path": "C:\\Windows\\System32\\notepad.exe", "label": "Блокнот", "icon": null }
  ],
  "recommended": {
    "maxItems": 6,
    "showApps": true,
    "showFiles": true,
    "pinned": [
      { "kind": "app", "target": "C:\\Windows\\System32\\calc.exe", "label": "Калькулятор", "status": "recently_launched", "lastUsed": null }
    ]
  },
  "categories": {
    "view": "categories",
    "quickIndex": true,
    "indexMode": "auto",
    "order": ["dev", "net", "system"],
    "hidden": ["games"],
    "overrides": {
      "C:\\Program Files\\SomeTool\\tool.exe": "utils"
    }
  },
  "bottom": {
    "profile": { "show": true, "name": null, "avatar": null },
    "shortcuts": [],
    "power": ["lock", "sleep", "restart", "shutdown", "sign_out"],
    "systemPlaces": true
  },
  "search": {
    "commands": [
      {
        "trigger": ">настройки",
        "title": "Параметры Windows",
        "description": "Открыть Параметры",
        "action": { "builtin": "settings" },
        "hint": null,
        "enabled": true
      },
      {
        "trigger": ">блокнот",
        "title": "Блокнот",
        "description": "Открыть пустой документ",
        "action": { "run": "notepad.exe" },
        "hint": null,
        "enabled": true
      }
    ],
    "calculator": true,
    "maxSuggestions": 8
  }
}
```

## Поля

### `pins` — сетка закреплённых

Порядок массива = порядок плиток. Два вида записей:

- `{ "kind": "app", "path": "...", "label": null, "icon": null }` — приложение (`.lnk`, `.exe` или `shell:AppsFolder\...`).
  `label` заменяет подпись, `icon` — путь к своей иконке.
- `{ "kind": "folder", "id": "...", "name": "...", "icon": null, "apps": [ ... ], "open": false }` — папка с приложениями.
  Схема уже принимается и сохраняется, но плитки-папки в интерфейсе пока не рисуются (следующий этап).

### `recommended` — блок «Рекомендуем»

- `maxItems` — сколько элементов показывать (1–8).
- `showApps` / `showFiles` — показывать приложения / недавние файлы.
- `pinned` — закреплённые вручную элементы, идут первыми:
  `kind` = `app` или `file`, `target` — путь, `label` — подпись,
  `status` — `recently_launched`, `frequently_used`, `just_now`, `yesterday`,
  `{ "minutes_ago": 10 }`, `{ "hours_ago": 2 }`, `{ "days_ago": 3 }` или `{ "custom": "текст" }`.

### `categories` — вид «Все приложения»

- `view` — `az` (А–Я) или `categories`.
- `order` — слаги категорий в нужном порядке; остальные идут после них в стандартном порядке.
  Слаги: `internet`, `media`, `graphics`, `games`, `office`, `dev`, `system`, `utils`, `other`.
- `hidden` — слаги скрытых категорий.
- `overrides` — путь приложения → слаг категории (принудительная категория, важнее таблицы).
- `quickIndex` — правый рельс букв в списке «Все приложения»; клик прокручивает к первой программе на эту букву.
- `indexMode` — `auto`/`letters` показывают только буквы, `letters_digits` добавляет `#` для имён, начинающихся с цифры.

### `bottom` — нижняя панель

- `power` — кнопки питания по порядку: `lock`, `sleep`, `restart`, `shutdown`, `sign_out`.
  Дубли убираются; пустой список = четыре стандартные кнопки. Перезагрузка и выключение
  срабатывают по второму клику (первый только «взводит» кнопку).
- `profile.show` / `profile.name` — профиль внизу: `show: false` прячет аватар и имя (уведомления и подсказки всё равно показываются), `name` заменяет имя пользователя.
- `profile.avatar` — путь к своей картинке (пока не применяется).
- `systemPlaces` — показывать системные места и кнопку «+» в нижней панели.
- `shortcuts` зарезервировано.

### `search` — поиск

- `calculator` — включить строку-калькулятор: `2+2`, `(1+2)*3`, `10%4`, `2^10`, запятая как разделитель.
  Результат показывается строкой `= 4` первой в списке; Enter копирует число в буфер обмена и закрывает «Пуск».
- `maxSuggestions` — предел числа строк в выдаче (1–16).
- `commands` — пользовательские команды. Триггер сравнивается с началом запроса:
  набрав `>`, вы увидите все команды с `>`; `>нас` найдёт `>настройки`.
  Поле `action`:
  - `{ "run": "командная строка" }` — запуск через `cmd /C`;
  - `{ "open": "путь или URI" }` — ShellExecute (файл, папка, `ms-settings:`, `https://...`);
  - `{ "builtin": "settings" | "task_manager" | "recycle_bin" | "lock" | "sign_out" }` — встроенные действия.

## Служебные файлы

- `%APPDATA%\topbar-start.json` — основной конфиг.
- `%APPDATA%\topbar-start.json.bad` — копия нечитаемого JSON (создаётся при ошибке разбора).
- `%APPDATA%\topbar-start.txt` — зеркало пинов для `rs-launcher`.
- `%APPDATA%\topbar-start-view.txt` — зеркало вида (`apps` или `categories`).

## Что ещё не подключено

Плитки-папки (`pins[].kind = "folder"`), аватар профиля (`bottom.profile.avatar`), дополнительные
кнопки (`bottom.shortcuts`), кэш иконок и индексация приложений. Эти поля сохраняются и не мешают
работе, но пока не влияют на интерфейс.
