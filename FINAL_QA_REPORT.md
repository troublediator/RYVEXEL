# RYVEXEL: итоговый отчёт QA и исправлений

- Ветка: `cursor/ryvexel-qa-fixes-9499`
- Исходный коммит `main`: `31fd402b4fedf914a8fa49687846c25d6e9315cd`
- Проверенный коммит с кодом: `209e2f5b7a2c59f9fe9c420ce9ad7e3bc86d1095`. Следующий коммит добавляет только этот отчёт; его SHA показывает `git log -1 --format=%H -- FINAL_QA_REPORT.md`.
- Исправлений: **50**
- Среда: облачная ВМ Ubuntu 24.04, Rust 1.101.0, Node.js 22.24.0, WebKitGTK 2.52.6. Проверки выполнены 30.12.2026 (МСК).

Локальный коммит с исправлениями остался на потерянном диске D: пользователя. Исправления сделаны заново по результатам повторного аудита. Все операции с файлами выполнялись только в изолированных временных каталогах. Быстрое и полное сканирование реальных дисков не запускалось.

## Исходное состояние

| Проверка на `main` | Статус | Результат |
|---|---|---|
| `cargo test --workspace` | PASS | 112 тестов |
| Тесты фронтенда | PASS | 20 тестов |
| ESLint | PASS | 1 предупреждение |
| `npm audit` | FAIL | 12 уязвимостей в dev-зависимостях, 3 критические; в production 0 |
| `cargo audit` | FAIL | RUSTSEC-2026-0459 |
| GitHub Actions на `main` (29.12.2026) | PASS | Все три процесса успешны |

## Найденные и исправленные проблемы

Тесты исправлений для Windows прошли в GitHub Actions на `windows-latest`. Ручная проверка интерфейса в Windows вынесена в отдельный раздел.

| № | Проблема | Исправление | Статус |
|---|---|---|---|
| 1 | Сеанс оставался `running` после аварийного завершения | При запуске первый экземпляр помечает такие сеансы `failed` с кодом `SCAN_INTERRUPTED`; приостановленные сохраняются | FIXED |
| 2 | Два одновременных запуска могли пройти проверку | Проверка, создание сеанса и захват слота выполняются под одной блокировкой | FIXED |
| 3 | Событие завершения приходило до освобождения слота | Слот освобождается до события | FIXED |
| 4 | Ошибки записи в БД терялись, паника потока оставляла сеанс активным | Сканирование завершается статусом `failed` | FIXED |
| 5 | Отмена во время анализа не останавливала его; пауза на этом этапе молча игнорировалась | Отмена прерывает анализ и имеет приоритет над паузой; пауза на этапе анализа отклоняется с `PAUSE_UNAVAILABLE` | FIXED |
| 6 | Анализ файлов держал блокировку БД и писал по одной записи | Чтение файлов вынесено из-под блокировки, запись идёт пачками | FIXED |
| 7 | Возобновление доверяло путям из контрольной точки | Пути, корни и тип контрольной точки сверяются с областью сканирования; недоступный корень оставляет сеанс на паузе | FIXED |
| 8 | Каталог, подменённый ссылкой, мог быть прочитан | Предки проверяются при обходе, возобновлении, анализе и поиске дубликатов | FIXED |
| 9 | Интерфейс терял управление активным сканированием после смены страницы, не обновлялся после отмены, допускал двойной запуск | Общий хук `useScanTask` подхватывает сеанс, обновляет состояние и защищает от повторных действий | FIXED |
| 10 | Причина сбоя сеанса не показывалась | Текст ошибки выводится на страницах сканирования и анализа | FIXED |
| 11 | Полное сканирование: в Windows кнопка всегда получала отказ, в Linux подтверждение не требовалось | Флажок подтверждения в интерфейсе; бэкенд требует подтверждение на всех платформах | FIXED |
| 12 | Быстрое сканирование в Windows проверяло пути Unix; один недопустимый корень ломал профиль | Набор корней зависит от ОС, каждый корень проходит ту же проверку, что и обход | FIXED |
| 13 | Полное сканирование включало сетевые тома | Сетевые тома исключены, в том числе вложенные точки монтирования Linux | FIXED |
| 14 | Тип тома Windows не определялся | Тип берётся из `GetDriveTypeW` | FIXED |
| 15 | Обход защиты путей Windows через ADS, конечные точки и пробелы, смешанные разделители, `\??\`, имена устройств | Лексическая проверка синтаксиса путей Windows | FIXED |
| 16 | Защита путей обходилась сегментами `.`, префиксом `\\?\`, короткими именами 8.3 | Нормализованное сравнение и раскрытие коротких имён | FIXED |
| 17 | Защищённые места были ограничены диском C: | Учитываются переменные окружения, корни дисков, системные каталоги и файлы на всех дисках, личные папки всех пользователей | FIXED |
| 18 | `path_is_within` принимал `..` и пустой корень; обратная косая черта в Unix считалась разделителем | Проверка вложенности исправлена | FIXED |
| 19 | Висячие ссылки не обнаруживались | Используется `symlink_metadata` | FIXED |
| 20 | Имена, которые искажаются при преобразовании, могли указать на другой файл | Такие имена пропускаются | FIXED |
| 21 | Один нечитаемый файл срывал поиск дубликатов | Нечитаемые и изменившие размер файлы пропускаются; нулевые индексы файлов Windows игнорируются | FIXED |
| 22 | Выделенный размер в Windows был недоступен | Читается через `FileStandardInfo` одним дескриптором вместе с остальными метаданными | FIXED |
| 23 | База заменялась пустой при любой ошибке открытия, включая новую схему; WAL оставался на месте | Замена только при повреждении, WAL и SHM переносятся вместе с базой | FIXED |
| 24 | Расширения в разном регистре считались отдельно; родитель файла в корне диска терял `\` | Статистика исправлена | FIXED |
| 25 | Повторные сканирования завышали число находок; анализ диска давал нулевой счётчик угроз | Находки считаются без повторов и только при наличии сеанса сканера | FIXED |
| 26 | Число приложений на обзоре всегда было недоступно | Показывается число сохранённых приложений | FIXED |
| 27 | Сканер показывал только 100 файлов и не имел поиска | Поиск по всем сохранённым путям и постраничный вывод | FIXED |
| 28 | Разбор импортов PE мог зациклиться надолго и неверно читал PE32+ | Лимиты на дескрипторы и записи, 8-байтовые записи PE32+ | FIXED |
| 29 | Проверка `integritySha256` базы индикаторов никогда не проходила | Хеш считается при пустом значении этого поля | FIXED |
| 30 | Правила YARA могли подключать другие файлы; поток продолжал работу после таймаута | `include` запрещён, сканеру задан таймаут | FIXED |
| 31 | Детектор и чтение конфигураций шли по ссылкам | Ссылки не открываются, объём чтения ограничен | FIXED |
| 32 | Примечание группировки в Windows сообщало об отсутствии инвентаря при его наличии | Текст зависит от наличия записей | FIXED |
| 33 | Превью очистки можно было выполнить повторно; повторы путей считались ошибками | Превью одноразовое, повторы игнорируются | FIXED |
| 34 | Очистка удаляла файл, переписанный с тем же размером | Сверяется время изменения | FIXED |
| 35 | Файл с именем `cache` считался кэшем | Учитываются только каталоги | FIXED |
| 36 | Восстановление с перезаписью могло уничтожить существующий файл и затронуть жёсткие ссылки | Копия проверяется во временном файле и заменяет цель переименованием | FIXED |
| 37 | Восстановление через ссылку в предках создавало каталоги снаружи | Предки проверяются всегда | FIXED |
| 38 | Ошибки копирования в карантин оставляли мусор; длина причины считалась в байтах | Копия удаляется при ошибке, длина считается в символах | FIXED |
| 39 | Системные утилиты Windows искались по имени | Запуск по абсолютному пути из `System32` | FIXED |
| 40 | Пути установки в кавычках и другом регистре не сопоставлялись | Кавычки убираются, регистр путей Windows не учитывается | FIXED |
| 41 | Долгие команды блокировали главный поток | Команды выполняются асинхронно | FIXED |
| 42 | Подтверждения очистки и карантина сохранялись после смены пути; действия можно было повторить | Подтверждение сбрасывается, кнопки блокируются на время операции | FIXED |
| 43 | Смена языка сбрасывала несохранённые настройки; `lang` документа не обновлялся | Правки сохраняются, `lang` обновляется | FIXED |
| 44 | Режимы нагрузки не влияли на работу | `low` и `balanced` делают паузы между пачками, `performance` работает без пауз | FIXED |
| 45 | Настройка блока магазина ни на что не влияла | Элемент скрыт, сохранённое значение не тронуто | FIXED |
| 46 | Уязвимости в dev-зависимостях npm | Обновлены vite, vitest, typescript-eslint | FIXED |
| 47 | RUSTSEC-2026-0459 в libsqlite3-sys | rusqlite обновлён до 0.41 | FIXED |
| 48 | Тесты ссылок падали в Windows без права на их создание | Используется junction; тест файловой ссылки пропускается только при ошибке 1314 | FIXED |
| 49 | CI: у `windows.yml` не были ограничены права; сбой раннего шага фронтенда в релизе мог пройти незамеченным | `contents: read`, единая команда `npm run check`, `cargo test --locked` | FIXED |
| 50 | Предупреждение ESLint и пустые модули-заглушки | Предупреждение устранено, пустые модули удалены | FIXED |

## Изменённые файлы

- `.github/workflows/linux-crates.yml`
- `.github/workflows/windows-release.yml`
- `.github/workflows/windows.yml`
- `CHANGELOG.md`
- `Cargo.lock`
- `README.md`
- `crates/ryvexel-db/Cargo.toml`
- `crates/ryvexel-db/src/integrity.rs`
- `crates/ryvexel-db/src/lib.rs`
- `crates/ryvexel-db/src/migrate.rs`
- `crates/ryvexel-db/src/quarantine.rs`
- `crates/ryvexel-db/src/scans.rs`
- `crates/ryvexel-db/src/threats.rs`
- `crates/ryvexel-db/tests/lifecycle.rs` (новый)
- `crates/ryvexel-detect/src/hash_db.rs`
- `crates/ryvexel-detect/src/pe.rs`
- `crates/ryvexel-detect/src/pipeline.rs`
- `crates/ryvexel-detect/src/yara_slot.rs`
- `crates/ryvexel-detect/tests/detect.rs`
- `crates/ryvexel-intel/src/collect.rs`
- `crates/ryvexel-paths/src/duplicates.rs`
- `crates/ryvexel-paths/src/hash.rs`
- `crates/ryvexel-paths/src/lib.rs`
- `crates/ryvexel-paths/src/metadata.rs`
- `crates/ryvexel-paths/src/safety.rs`
- `crates/ryvexel-paths/src/validate.rs`
- `crates/ryvexel-paths/src/walk.rs`
- `crates/ryvexel-paths/tests/safety.rs`
- `crates/ryvexel-paths/tests/scope.rs` (новый)
- `crates/ryvexel-paths/tests/walk.rs`
- `docs/quarantine-cleanup.md`
- `docs/threat-detection.md`
- `eslint.config.js`
- `package-lock.json`
- `package.json`
- `src-tauri/Cargo.toml`
- `src-tauri/src/app_manager/mod.rs`
- `src-tauri/src/cleanup/mod.rs`
- `src-tauri/src/commands/apps.rs`
- `src-tauri/src/commands/history.rs`
- `src-tauri/src/commands/overview.rs`
- `src-tauri/src/commands/quarantine.rs`
- `src-tauri/src/commands/scan.rs`
- `src-tauri/src/database/mod.rs` (удалён)
- `src-tauri/src/disk_analyzer/mod.rs` (удалён)
- `src-tauri/src/drives.rs`
- `src-tauri/src/events.rs`
- `src-tauri/src/file_intelligence/mod.rs`
- `src-tauri/src/lib.rs`
- `src-tauri/src/overview.rs`
- `src-tauri/src/platform/mod.rs`
- `src-tauri/src/quarantine/mod.rs`
- `src-tauri/src/scan_profiles.rs`
- `src-tauri/src/scanner/mod.rs`
- `src-tauri/src/security/mod.rs`
- `src-tauri/src/state.rs`
- `src-tauri/src/system_monitor/sources.rs`
- `src-tauri/src/threat_detection/mod.rs`
- `src/app/App.test.tsx`
- `src/i18n/LocaleContext.tsx`
- `src/i18n/messages.ts`
- `src/pages/ApplicationManager/ApplicationManagerPage.tsx`
- `src/pages/Cleanup/CleanupPage.test.tsx`
- `src/pages/Cleanup/CleanupPage.tsx`
- `src/pages/DiskAnalyzer/DiskAnalyzerPage.test.tsx`
- `src/pages/DiskAnalyzer/DiskAnalyzerPage.tsx`
- `src/pages/Quarantine/QuarantinePage.test.tsx`
- `src/pages/Quarantine/QuarantinePage.tsx`
- `src/pages/SecurityScanner/SecurityScannerPage.test.tsx`
- `src/pages/SecurityScanner/SecurityScannerPage.tsx`
- `src/pages/Settings/SettingsPage.test.tsx`
- `src/pages/Settings/SettingsPage.tsx`
- `src/pages/SystemMonitor/SystemMonitorPage.tsx`
- `src/services/ipc.ts`
- `src/services/useScanTask.ts` (новый)
- `src/types/ipc.ts`

## Добавленные тесты

49 тестов Rust (47 выполняются в Linux, 2 только в Windows) и 6 тестов фронтенда. Дополнены проверки в тестах настроек, очистки и карантина.

- `crates/ryvexel-db/tests/lifecycle.rs`: `interrupted_sessions_fail_and_paused_sessions_survive`, `search_is_literal_and_paged`, `totals_merge_extension_case_and_keep_drive_root`, `repeated_scans_do_not_inflate_open_findings`, `recovery_leaves_a_newer_database_in_place`
- `crates/ryvexel-detect/src/hash_db.rs`: `accepts_a_matching_integrity_hash_and_rejects_edits`
- `crates/ryvexel-detect/src/yara_slot.rs`: `rules_cannot_include_other_files`
- `crates/ryvexel-detect/tests/detect.rs`: `pe32_plus_imports_use_eight_byte_thunks`, `hostile_import_table_is_bounded`, `detector_does_not_follow_symlinks`
- `crates/ryvexel-intel/src/collect.rs`: `windows_note_reflects_existing_inventory`
- `crates/ryvexel-paths/tests/scope.rs`: `windows_syntax_rejects_rewritten_and_redirected_paths`, `directory_root_rejects_namespace_paths`, `windows_protection_covers_aliases_and_every_drive`, `containment_rejects_parent_segments_and_empty_roots`, `unix_backslash_is_an_ordinary_character`, `walk_stays_inside_root_and_skips_links_outside`, `resume_rejects_checkpoint_paths_outside_root`, `resume_does_not_follow_a_directory_replaced_by_a_link`, `dangling_links_and_non_utf8_names_are_not_followed`, `missing_tail_passes_link_check`, `vanished_or_resized_files_do_not_abort_duplicate_search`, `remote_mounts_are_parsed_from_mountinfo`, `windows_reports_allocated_size`
- `src-tauri/src/app_manager/mod.rs`: `windows_install_locations_ignore_case_and_quotes`
- `src-tauri/src/cleanup/mod.rs`: `executed_preview_cannot_run_again_and_repeats_count_once`, `same_size_rewrite_is_not_deleted`, `a_file_named_cache_is_not_a_cache_folder`
- `src-tauri/src/commands/scan.rs`: `full_scan_needs_confirmation_or_a_root`, `unknown_profiles_are_rejected`
- `src-tauri/src/drives.rs`: `full_scan_excludes_network_volumes`
- `src-tauri/src/overview.rs`: `overview_counts_stored_apps_and_ignores_disk_only_scans`
- `src-tauri/src/platform/mod.rs`: `only_one_instance_owns_the_data_directory`
- `src-tauri/src/quarantine/mod.rs`: `overwrite_restore_replaces_only_the_target_link`, `failed_restore_copy_keeps_the_existing_file`, `restore_through_a_linked_ancestor_creates_nothing`
- `src-tauri/src/scan_profiles.rs`: `linked_profile_root_is_reported_unavailable`, `windows_quick_scan_ignores_unix_locations`
- `src-tauri/src/scanner/mod.rs`: `completed_scan_analyzes_only_its_root_and_frees_the_slot_first`, `concurrent_starts_admit_exactly_one`, `pause_resume_across_roots_keeps_totals_and_scope`, `cancelling_a_paused_scan_unblocks_new_scans`, `cancel_wins_over_pause_and_skips_analysis`, `analysis_honors_cancel_and_scope_and_refuses_pause`, `bad_checkpoints_leave_the_session_paused`, `storage_failure_fails_the_scan`, `worker_panic_fails_the_scan_and_frees_the_slot`, `load_modes_rest_for_different_times`, `disk_analysis_stores_duplicates`
- `src/pages/SecurityScanner/SecurityScannerPage.test.tsx`: подтверждение полного сканирования, возврат к активному сеансу и отмена, опрос после возобновления, вывод ошибки сеанса, поиск и страницы
- `src/pages/Cleanup/CleanupPage.test.tsx`: сброс превью при смене каталога

## Результаты тестов

| Набор | Статус | Результат |
|---|---|---|
| `cargo test --workspace --locked` | PASS | 159 из 159 |
| `ryvexel` (src-tauri) | PASS | 69 |
| `ryvexel-db` | PASS | 24 |
| `ryvexel-detect` | PASS | 17 |
| `ryvexel-intel` | PASS | 21 |
| `ryvexel-paths` | PASS | 28 |
| `npm run typecheck` | PASS | Без ошибок |
| `npm run lint` | PASS | 0 ошибок, 0 предупреждений |
| `npm run test` | PASS | 26 из 26 |

## Сборки

| Сборка | Статус | Результат |
|---|---|---|
| `npm run build` | PASS | JS 350 КБ |
| `npm run tauri build` (release, Linux) | PASS | `target/release/ryvexel`; пакеты deb, rpm, AppImage, pacman |
| Запуск бинарника из распакованного deb | PASS | Окно открылось, история прочитана |
| Установка deb в систему | NOT TESTED | Проверен только запуск из распакованного пакета |
| `cargo check --target x86_64-pc-windows-gnu -p ryvexel --tests` | PASS | Код для Windows компилируется |

## CI и GitHub Actions

Проверены три процесса. YAML корректен. `windows-release.yml` запускается только для `main` и вручную, поэтому отправка ветки не создаёт релиз.

Блокировка GitHub Actions из-за оплаты для этого репозитория не подтвердилась: оба задания получили раннеры и выполнились.

| Процесс | Статус | Результат | Запуск |
|---|---|---|---|
| Linux crate tests | PASS | 90 из 90 | https://github.com/troublediator/RYVEXEL/actions/runs/52645116721 |
| windows | PASS | 26 тестов фронтенда, 152 теста Rust | https://github.com/troublediator/RYVEXEL/actions/runs/52645116718 |

GitHub предупреждает, что `actions/checkout@v4` и `actions/setup-node@v4` рассчитаны на Node.js 20. На результат это не повлияло. Все запуски ветки: https://github.com/troublediator/RYVEXEL/actions?query=branch%3Acursor%2Fryvexel-qa-fixes-9499

## Безопасность

| Проверка | Статус | Результат |
|---|---|---|
| `npm audit` | FIXED | 0 уязвимостей |
| `cargo audit` | FIXED | 0 уязвимостей; остаётся предупреждение о неподдерживаемом `chrono` в транзитивных зависимостях |
| Поиск секретов в репозитории | PASS | Совпадений с типовыми шаблонами ключей нет |
| SQL-инъекции | PASS | Значения передаются параметрами, поиск использует `instr` |
| XSS | PASS | `dangerouslySetInnerHTML` и `innerHTML` не используются, CSP строгая |
| Права Tauri | PASS | Только базовые права окна и событий, без плагинов ФС и оболочки |
| Выход за пределы каталога | FIXED | Проверено тестами и живым запуском |
| Запуск системных утилит | FIXED | Абсолютные пути в Windows, аргументы фиксированы |

## Проверка интерфейса

Release-сборка управлялась через `tauri-driver` в настоящем окне с изолированным каталогом данных.

| Сценарий | Статус |
|---|---|
| Навигация по всем 9 экранам без ошибок | PASS |
| Смена языка с сохранением правок, сохранение настроек | PASS |
| Кнопка полного сканирования недоступна без подтверждения; бэкенд отклоняет запрос без него | PASS |
| Ошибка при относительном пути | PASS |
| Сканирование 152 файлов, распознан повреждённый PE, страницы и поиск | PASS |
| Пауза, возобновление, возврат к сеансу после смены экрана, отмена | PASS |
| Восстановление после принудительного завершения процесса | PASS |
| Анализ диска, дубликаты, поиск | PASS |
| Очистка: защищённый путь отклонён, удалён только подтверждённый тестовый файл | PASS |
| Карантин, восстановление, удаление тестового файла | PASS |
| История и 5 вкладок мониторинга | PASS |
| Окно 960×640: горизонтального переполнения нет | PASS |
| Сканирование 20 000 файлов (29 с) | PASS |
| Сканирование изолированного каталога со ссылкой наружу: 0 записей вне каталога, внешний файл не изменён и не прочитан | PASS |

## Оставшиеся проблемы

| Проблема | Статус | Комментарий |
|---|---|---|
| Пустые база индикаторов и правила YARA | BLOCKED | Нужен утверждённый источник данных |
| Нагрузка системы в Windows на обзоре | NOT TESTED | Не реализовано; у Windows нет аналога load average |
| Оценка очищаемого места на обзоре | NOT TESTED | Общесистемная оценка не собирается |
| Поиск анализатора диска ограничен 100 крупнейшими файлами | NOT TESTED | Задокументированное ограничение |
| Быстрое сканирование не читает ключи Run; нет инвентаря AppX и части сигналов группировки | NOT TESTED | Не реализовано в продукте |
| Поиск без учёта регистра только для ASCII | NOT TESTED | Ограничение `lower()` в SQLite |
| Служебные сообщения бэкенда на английском | NOT TESTED | Не локализованы |
| Предупреждения компилятора о неиспользуемых функциях другой ОС | NOT TESTED | Существовали ранее, на работу не влияют |
| Живой запуск быстрого и полного сканирования всего хоста | NOT TESTED | Запрещён условиями проверки; логика покрыта тестами на временных каталогах |

## Проверка в облачной Windows (заполняется отдельно)

Этот раздел оставлен для проверки на отдельной облачной ВМ Windows.

| Проверка | Статус | Результат |
|---|---|---|
| `cargo test --workspace --locked` | NOT TESTED | |
| `npm ci` и `npm run check` | NOT TESTED | |
| `npm run tauri build` | NOT TESTED | |
| Запуск приложения с изолированными данными | NOT TESTED | |
| Сканирование временного каталога, junction наружу | NOT TESTED | |
| Пауза, возобновление, отмена, прерывание | NOT TESTED | |
| Подтверждение полного сканирования (без запуска) | NOT TESTED | |
| Отклонение опасных путей Windows и короткие имена 8.3 | NOT TESTED | |
| Типы томов и выделенный размер файлов | NOT TESTED | |
| Очистка и карантин на тестовых файлах, ACL | NOT TESTED | |
| Диспетчер приложений и мониторинг (только чтение) | NOT TESTED | |
| Установка и удаление в изолированной среде | NOT TESTED | |

## Что требует настоящего ПК пользователя с Windows

Причина для всех пунктов: диск D: на ПК пользователя потерян, работа велась в облаке, доступа к этому ПК нет.

| Проверка | Статус |
|---|---|
| Запуск поверх существующей базы пользователя и закрытие старого зависшего сеанса | BLOCKED |
| Тесты ссылок под обычной учётной записью пользователя | BLOCKED |
| Реальные диски, съёмные и сетевые тома пользователя | BLOCKED |
| Инвентарь установленных приложений и группировка на данных пользователя | BLOCKED |
| Работа вместе с антивирусом и заблокированными файлами на этом ПК | BLOCKED |
| Масштабирование и мониторы пользователя | BLOCKED |
| Производительность на больших объёмах реальных данных | BLOCKED |

## Общая готовность

Ветка готова к ревью и к проверке интерфейса в Windows. Известных блокирующих дефектов в проверенной части нет. До выпуска нужны результаты проверки в облачной Windows и на ПК пользователя. Продукт по-прежнему не обнаруживает реальные угрозы, пока база индикаторов и правила YARA пусты.
