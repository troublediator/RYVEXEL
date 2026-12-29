export type Locale = "ru" | "en";

export type Messages = {
  brandNote: string;
  navAria: string;
  sidebarStore: string;
  topbarShell: string;
  topbarOffline: string;
  emptyDefaultTitle: string;
  notAvailable: string;
  yes: string;
  no: string;
  common: {
    sessionError: string;
    actionError: string;
    previousPage: string;
    nextPage: string;
    pageRange: string;
    pause: string;
    resume: string;
    cancel: string;
    directoryPath: string;
    pathPlaceholder: string;
    loading: string;
  };
  fileTable: {
    empty: string;
    name: string;
    path: string;
    size: string;
    allocated: string;
    created: string;
    modified: string;
    accessed: string;
    status: string;
    accessedNote: string;
  };
  nav: {
    dashboard: string;
    securityScanner: string;
    diskAnalyzer: string;
    applicationManager: string;
    systemMonitor: string;
    cleanup: string;
    quarantine: string;
    history: string;
    settings: string;
  };
  dashboard: {
    title: string;
    description: string;
    loadError: string;
    emptyDetail: string;
    metricComputer: string;
    metricProtection: string;
    metricLastScan: string;
    metricDetections: string;
    metricDisk: string;
    metricApps: string;
    metricCleanable: string;
    metricLoad: string;
    statusPartial: string;
    statusUnavailable: string;
    lastScanLine: string;
    detectionsLine: string;
    diskLine: string;
  };
  settings: {
    title: string;
    description: string;
    loadError: string;
    saveError: string;
    saved: string;
    loadMode: string;
    loadModeHelp: string;
    historySessionLimit: string;
    historyMaxAge: string;
    language: string;
    languageRu: string;
    languageEn: string;
    languageHelp: string;
    save: string;
    loading: string;
  };
  scanner: {
    confirmFull: string;
    searchFiles: string;
    noSearchMatch: string;
    title: string;
    description: string;
    startError: string;
    profilesTitle: string;
    profilesHelp: string;
    quickScan: string;
    fullScan: string;
    scanDirectory: string;
    scanning: string;
    paused: string;
    emptyDetail: string;
    sessionLine: string;
    threatMissing: string;
    threatAnalyzed: string;
    authenticodeLine: string;
    storedFindings: string;
    noFindings: string;
    findingLine: string;
  };
  disk: {
    title: string;
    description: string;
    startError: string;
    mountsTitle: string;
    mountsEmpty: string;
    mountsLoading: string;
    mountUsed: string;
    useMount: string;
    analyze: string;
    walking: string;
    paused: string;
    emptyDetail: string;
    sessionLine: string;
    totalSize: string;
    allocated: string;
    allocatedMissing: string;
    detectorNote: string;
    folderNav: string;
    folderNavHelp: string;
    back: string;
    walkRoot: string;
    currentFolder: string;
    entireWalk: string;
    noChildFolders: string;
    noCheckedFiles: string;
    openFolder: string;
    useForAnalyze: string;
    filesLabel: string;
    fileLabel: string;
    byExtension: string;
    searchFiles: string;
    sortFiles: string;
    sortSize: string;
    sortModified: string;
    sortName: string;
    duplicates: string;
    duplicatesHelp: string;
    noDuplicates: string;
    noDuplicatesMatch: string;
    groupsLine: string;
    groupPaths: string;
    hardlinkOnly: string;
    largestFiles: string;
    largestFilesHelp: string;
    noSearchMatch: string;
    noFilesInFolder: string;
    appGroups: string;
    groupingMissing: string;
    groupingSummary: string;
    unavailableSignals: string;
    noGroups: string;
    groupSummary: string;
    memberLine: string;
    possibleLinks: string;
    possibleLinksHelp: string;
    possibleLinkLine: string;
  };
  monitor: {
    title: string;
    description: string;
    tabProcesses: string;
    tabStartup: string;
    tabServices: string;
    tabTasks: string;
    tabNetwork: string;
    hostNote: string;
    searchProcesses: string;
    processesUnavailable: string;
    noProcessMatch: string;
    pid: string;
    name: string;
    parent: string;
    memory: string;
    path: string;
    cpu: string;
    started: string;
    notMeasured: string;
    searchRows: string;
    noRows: string;
    source: string;
    detail: string;
    emptyDetail: string;
  };
  cleanup: {
    title: string;
    description: string;
    previewError: string;
    preview: string;
    emptyDetail: string;
    categoryLine: string;
    location: string;
    confirmDelete: string;
    deleteSelected: string;
    resultLine: string;
    catTemporary: string;
    catTemporaryConsequence: string;
    catBrowser: string;
    catBrowserConsequence: string;
    catAppCache: string;
    catAppCacheConsequence: string;
    catLogs: string;
    catLogsConsequence: string;
    catRecycle: string;
    catRecycleConsequence: string;
    catRecycleLimit: string;
    catInstallers: string;
    catInstallersConsequence: string;
    catDumps: string;
    catDumpsConsequence: string;
    catUpdates: string;
    catUpdatesConsequence: string;
    catUpdatesLimit: string;
  };
  quarantine: {
    title: string;
    description: string;
    quarantineError: string;
    filePath: string;
    reason: string;
    confirmQuarantine: string;
    quarantineFile: string;
    emptyDetail: string;
    storeDir: string;
    itemLine: string;
    storedCopy: string;
    originalRemoved: string;
    isolationIncomplete: string;
    checkIntegrity: string;
    confirmRestore: string;
    confirmOverwrite: string;
    restore: string;
    restoreBlocked: string;
    confirmDelete: string;
    deletePermanently: string;
  };
  history: {
    title: string;
    description: string;
    limitsLine: string;
    emptyDetail: string;
    loadingDetail: string;
    scans: string;
    detections: string;
    cleanup: string;
    quarantine: string;
    noScans: string;
    noDetections: string;
    noCleanups: string;
    noQuarantines: string;
    scanLine: string;
    detectionLine: string;
    cleanupLine: string;
    quarantineLine: string;
  };
  apps: {
    title: string;
    description: string;
    readUninstall: string;
    emptyApps: string;
    loadingDetail: string;
    appLine: string;
    noInstallLocation: string;
    listResiduals: string;
    residualsTitle: string;
    noResiduals: string;
  };
};

export const en: Messages = {
  brandNote: "Working name · Foundation",
  navAria: "Main",
  sidebarStore: "Store advertising stays hidden until a shop URL and text are provided.",
  topbarShell: "Local desktop shell",
  topbarOffline: "No network required",
  emptyDefaultTitle: "Data is not available yet",
  notAvailable: "not available",
  yes: "yes",
  no: "no",
  common: {
    sessionError: "Scan error: {message}",
    actionError: "The action failed.",
    previousPage: "Previous page",
    nextPage: "Next page",
    pageRange: "Files {from}–{to} of {total}",
    pause: "Pause",
    resume: "Resume",
    cancel: "Cancel",
    directoryPath: "Directory path",
    pathPlaceholder: "/absolute/path",
    loading: "Loading…",
  },
  fileTable: {
    empty: "No walked files are stored for this session.",
    name: "Name",
    path: "Path",
    size: "Size",
    allocated: "Allocated",
    created: "Created",
    modified: "Modified",
    accessed: "Accessed",
    status: "Status",
    accessedNote:
      "Accessed time is a filesystem timestamp. It is not the last time an application ran.",
  },
  nav: {
    dashboard: "Dashboard",
    securityScanner: "Security Scanner",
    diskAnalyzer: "Disk Analyzer",
    applicationManager: "Application Manager",
    systemMonitor: "System Monitor",
    cleanup: "Cleanup",
    quarantine: "Quarantine",
    history: "History",
    settings: "Settings",
  },
  dashboard: {
    title: "Dashboard",
    description:
      "This page shows only values from stored scans or from this machine. It does not invent a security percentage.",
    loadError: "Overview could not be loaded.",
    emptyDetail:
      "Protection status, installed applications, and cleanable space stay unavailable until those collections exist. No security percentage is shown.",
    metricComputer: "Computer status",
    metricProtection: "Protection status",
    metricLastScan: "Last scan",
    metricDetections: "Open detections",
    metricDisk: "Disk space",
    metricApps: "Installed applications",
    metricCleanable: "Cleanable space",
    metricLoad: "System load",
    statusPartial: "Partial data from stored scans or this machine",
    statusUnavailable: "Data is not available yet",
    lastScanLine: "{status}: {checked} checked, {skipped} skipped",
    detectionsLine: "{count} stored findings",
    diskLine: "{name}: {free} free of {total} bytes",
  },
  settings: {
    title: "Settings",
    description:
      "These values are stored in the local SQLite database. Store advertising, donations, updates, and signing are not configured.",
    loadError: "Settings could not be loaded.",
    saveError: "Settings could not be saved.",
    saved: "Settings saved to the local database.",
    loadMode: "Load mode",
    loadModeHelp: "low rests longest between file batches, balanced rests briefly, performance does not rest.",
    historySessionLimit: "History session limit",
    historyMaxAge: "History maximum age, days",
    language: "Interface language",
    languageRu: "Russian",
    languageEn: "English",
    languageHelp:
      "Default is Russian when no language was saved before. The choice is stored in the local database and survives restart. It does not follow the operating system locale.",
    save: "Save settings",
    loading: "Loading settings…",
  },
  scanner: {
    confirmFull: "I confirm a full scan of all {count} listed roots. It may take a long time.",
    searchFiles: "Search stored files",
    noSearchMatch: "No stored files matched this search.",
    title: "Security Scanner",
    description:
      "Scan one selected directory with the local detector. This page shows only stored results. It does not promise complete detection and does not replace Microsoft Defender.",
    startError: "Directory walk could not start.",
    profilesTitle: "Quick Scan and Full Scan",
    profilesHelp:
      "These profiles scan only roots that exist on this host. Missing Windows locations are listed as unavailable. An empty indicator database is not a clean-machine result.",
    quickScan: "Quick Scan",
    fullScan: "Full Scan",
    scanDirectory: "Scan directory",
    scanning: "Scanning {path}",
    paused:
      "Scan paused. A checkpoint was saved, and Resume continues from that checkpoint.",
    emptyDetail:
      "Choose a directory to scan. This page shows only stored results and does not show sample detections.",
    sessionLine: "Session {status}: {checked} files checked, {skipped} skipped.",
    threatMissing:
      "Threat detection results have not been stored for this session. No detections are invented.",
    threatAnalyzed:
      "Analyzed {analyzed} files, skipped {skipped}, corrupt PE files {corrupt}.",
    authenticodeLine:
      "Authenticode: {authenticode}. YARA rules installed: {yara}. Indicator database installed: {indicators}. Version {version}. License {license}.",
    storedFindings: "Stored findings",
    noFindings:
      "No findings were stored for this session. That is not a statement that the files are clean.",
    findingLine:
      "{wording} {path}. Severity {severity}, confidence {confidence}. Source {source}.",
  },
  disk: {
    title: "Disk Analyzer",
    description:
      "Analyze one selected directory. Mounted filesystems below are read from this host. Walked file sizes come only from that walk.",
    startError: "Directory analysis could not start.",
    mountsTitle: "Mounted filesystems",
    mountsEmpty: "No mounted filesystem sizes are available from this host.",
    mountsLoading: "Mounted filesystems have not been read. No drive letters are shown.",
    mountUsed: "{fs}: {used} used, {free} free of {total} bytes",
    useMount: "Use {path}",
    analyze: "Analyze directory",
    walking: "Walking {path}",
    paused:
      "Scan paused. A checkpoint was saved, and Resume continues from that checkpoint.",
    emptyDetail:
      "Enter an absolute directory path to walk real files. No drive sizes are shown until that walk finishes.",
    sessionLine: "Session {status}: {checked} files checked, {skipped} skipped.",
    totalSize: "Total size of checked files: {bytes} bytes.",
    allocated: "Allocated size: {bytes} bytes",
    allocatedMissing: "Allocated size: not available for every file",
    detectorNote:
      "The local detector is present. This directory walk does not classify files as threats. Security Scanner stores detection results separately. An empty indicator database is not a clean-machine result.",
    folderNav: "Folder navigation",
    folderNavHelp:
      "Drill into stored folder totals from this walk. Back returns one level. This does not invent folders that were not part of the walk. Use still fills the analyze path field.",
    back: "Back",
    walkRoot: "Walk root",
    currentFolder: "Current folder: {path}",
    entireWalk: "(entire walk result)",
    noChildFolders: "No further stored child folders under this path.",
    noCheckedFiles: "No checked files are stored for this walk.",
    openFolder: "Open {path}",
    useForAnalyze: "Use for analyze",
    filesLabel: "{count} files",
    fileLabel: "1 file",
    byExtension: "Size by extension",
    searchFiles: "Search listed files and duplicates",
    sortFiles: "Sort listed files",
    sortSize: "Size",
    sortModified: "Modified time",
    sortName: "Name",
    duplicates: "Duplicates",
    duplicatesHelp:
      "Groups use size, then SHA-256. Hard links that share one identity do not add wasted bytes. This page does not delete duplicate files. Search and the current folder filter both apply. Reclaimable bytes are the sum of wasted bytes across listed groups; nothing is deleted automatically.",
    noDuplicates: "No duplicate groups were found in this walk.",
    noDuplicatesMatch: "No duplicate groups matched the current search.",
    groupsLine: "{count} groups, reclaimable {bytes} bytes across the listed groups.",
    groupPaths:
      "{members} paths, {size} bytes each, wasted {wasted} bytes{hardlink}. SHA-256 {hash}…",
    hardlinkOnly: " (hard links only)",
    largestFiles: "Largest files",
    largestFilesHelp:
      "The table lists {listed} of {stored} stored paths, largest first. Search, sort, and the current folder filter apply to those listed paths.",
    noSearchMatch: "No listed files matched the current search.",
    noFilesInFolder: "No listed files are under the current folder filter.",
    appGroups: "Application groups",
    groupingMissing:
      "Grouping has not been stored for this session. No application groups are invented.",
    groupingSummary:
      "Application records used: {count}. Inclusion threshold: {threshold}. A name match alone does not merge files.",
    unavailableSignals: "Unavailable signals: {signals}.",
    noGroups: "No application groups were formed from the available signals.",
    groupSummary:
      "{name}: {members} files, {bytes} bytes, group confidence {confidence}{primary}. Config {config}, cache {cache}, logs {logs}.",
    memberLine:
      "{path} — confidence {confidence}, {bytes} bytes{signals}",
    possibleLinks: "Possible links, not included",
    possibleLinksHelp: "These paths stay out of group totals. They are not auto-merged.",
    possibleLinkLine:
      "{path} → {name}: confidence {confidence}. {reason}{signals}",
  },
  monitor: {
    title: "System Monitor",
    description:
      "Rows come from sources that exist on this host. A Windows source that cannot be read here is marked unavailable. This page does not stop processes.",
    tabProcesses: "Processes",
    tabStartup: "Startup",
    tabServices: "Services",
    tabTasks: "Scheduled Tasks",
    tabNetwork: "Network Activity",
    hostNote: "{host}. This page does not stop processes.",
    searchProcesses: "Search processes",
    processesUnavailable:
      "Process list is unavailable on this host. No sample processes are shown.",
    noProcessMatch: "No processes matched the current search.",
    pid: "PID",
    name: "Name",
    parent: "Parent",
    memory: "Memory",
    path: "Path",
    cpu: "CPU",
    started: "Started",
    notMeasured: "not measured",
    searchRows: "Search rows",
    noRows: "No rows are listed for this source.",
    source: "Source",
    detail: "Detail",
    emptyDetail:
      "System monitoring has not been loaded. This page does not show sample processes or load figures.",
  },
  cleanup: {
    title: "Cleanup",
    description:
      "Cleanup shows a preview first: count, size, location, category, and consequence. Deletion uses only confirmed paths.",
    previewError: "Cleanup preview could not run.",
    preview: "Preview directory",
    emptyDetail:
      "Categories stay empty until a real directory preview finds files. No junk sizes are estimated.",
    categoryLine: "{label}: {count} files, {bytes} bytes{location}. {consequence}{limitation}",
    location: ", location {path}",
    confirmDelete: "I confirm deletion of the selected preview paths",
    deleteSelected: "Delete selected paths",
    resultLine: "Deleted {deleted} files, {bytes} bytes. Failed {failed}.",
    catTemporary: "Temporary Files",
    catTemporaryConsequence: "Removes files whose names end in .tmp or .temp.",
    catBrowser: "Browser Cache",
    catBrowserConsequence:
      "Removes cache files under a browser cache folder that was actually found.",
    catAppCache: "Application Cache",
    catAppCacheConsequence: "Removes files under a cache folder that was actually found.",
    catLogs: "Logs",
    catLogsConsequence: "Removes files whose names end in .log.",
    catRecycle: "Recycle Bin",
    catRecycleConsequence: "This build does not empty the recycle bin.",
    catRecycleLimit:
      "Recycle Bin cleanup needs the documented Windows APIs and is not performed here.",
    catInstallers: "Old Installers",
    catInstallersConsequence: "Removes installer files whose names end in .msi or .msix.",
    catDumps: "Crash Dumps",
    catDumpsConsequence: "Removes files whose names end in .dmp or .mdmp.",
    catUpdates: "Temporary Update Files",
    catUpdatesConsequence: "System update files are not deleted by this application.",
    catUpdatesLimit:
      "Temporary update files stay listed as not deleted by this application.",
  },
  quarantine: {
    title: "Quarantine",
    description:
      "Quarantine copies a file, verifies SHA-256, and removes the original only after the copy matches and you confirm.",
    quarantineError: "The file was not quarantined.",
    filePath: "File path",
    reason: "Reason",
    confirmQuarantine:
      "I confirm the original file may be removed after a verified quarantine copy exists",
    quarantineFile: "Quarantine file",
    emptyDetail: "No files are in quarantine. This page does not list sample items.",
    storeDir: "Quarantine store directory: {path}",
    itemLine: "{path} — {reason}. Hash {hash}. Status {status}. Time {time}.",
    storedCopy: "Stored copy: {path}",
    originalRemoved: "Original removed: {removed}. Isolation complete: {isolated}.",
    isolationIncomplete:
      "Isolation is not complete. The original file is still present.",
    checkIntegrity: "Check integrity",
    confirmRestore: "I confirm restore",
    confirmOverwrite: "I confirm overwrite if the original path is occupied",
    restore: "Restore",
    restoreBlocked:
      "Restore is blocked because the stored copy no longer matches the recorded hash.",
    confirmDelete: "I confirm permanent deletion",
    deletePermanently: "Delete permanently",
  },
  history: {
    title: "History",
    description:
      "Scan, detection, cleanup, and quarantine history is read from the local database, within the saved retention limits.",
    limitsLine: "Session limit {sessions}. Maximum age {days} days.",
    emptyDetail:
      "The local database has no scan, detection, cleanup, or quarantine records in the current retention window. An empty database is not displayed as a completed scan.",
    loadingDetail: "History has not been loaded. No sample sessions are shown.",
    scans: "Scans",
    detections: "Detections",
    cleanup: "Cleanup",
    quarantine: "Quarantine",
    noScans: "No stored scan sessions are in this window.",
    noDetections: "No stored detections are in this window.",
    noCleanups: "No stored cleanup records are in this window.",
    noQuarantines: "No stored quarantine records are in this window.",
    scanLine:
      "{kind} {status}: {checked} checked, {skipped} skipped, started {started}{error}",
    detectionLine:
      "{wording} {path}. Severity {severity}, confidence {confidence}.",
    cleanupLine:
      "{category} {status}, started {started}{deleted}{bytes}",
    quarantineLine: "{path} — {reason}. Status {status}. Time {time}.",
  },
  apps: {
    title: "Application Manager",
    description:
      "Installed applications are shown only from stored uninstall records. This page does not run an uninstaller.",
    readUninstall: "Read uninstall records",
    emptyApps: "No installed applications are stored. This page does not list sample programs.",
    loadingDetail:
      "Application inventory has not been loaded. No sample programs are shown.",
    appLine: "{name}{publisher}{version}. Source {source}.{location}",
    noInstallLocation: " No install location.",
    listResiduals: "List residual paths",
    residualsTitle: "Residual paths for {name}",
    noResiduals: "No residual paths were listed.",
  },
};

export const ru: Messages = {
  brandNote: "Рабочее имя · Основа",
  navAria: "Основная навигация",
  sidebarStore:
    "Реклама магазина скрыта, пока не заданы адрес магазина и текст.",
  topbarShell: "Локальная оболочка",
  topbarOffline: "Сеть не нужна",
  emptyDefaultTitle: "Данных пока нет",
  notAvailable: "нет данных",
  yes: "да",
  no: "нет",
  common: {
    sessionError: "Ошибка сканирования: {message}",
    actionError: "Не удалось выполнить действие.",
    previousPage: "Предыдущая страница",
    nextPage: "Следующая страница",
    pageRange: "Файлы {from}–{to} из {total}",
    pause: "Пауза",
    resume: "Продолжить",
    cancel: "Отмена",
    directoryPath: "Путь к каталогу",
    pathPlaceholder: "/абсолютный/путь",
    loading: "Загрузка…",
  },
  fileTable: {
    empty: "Для этого сеанса нет сохранённых файлов обхода.",
    name: "Имя",
    path: "Путь",
    size: "Размер",
    allocated: "Выделено",
    created: "Создан",
    modified: "Изменён",
    accessed: "Доступ",
    status: "Статус",
    accessedNote:
      "Время доступа — метка файловой системы, а не момент последнего запуска программы.",
  },
  nav: {
    dashboard: "Обзор",
    securityScanner: "Сканер безопасности",
    diskAnalyzer: "Анализ диска",
    applicationManager: "Приложения",
    systemMonitor: "Монитор системы",
    cleanup: "Очистка",
    quarantine: "Карантин",
    history: "История",
    settings: "Настройки",
  },
  dashboard: {
    title: "Обзор",
    description:
      "Здесь только значения из сохранённых сканирований или с этого компьютера. Процент «безопасности» не придумывается.",
    loadError: "Не удалось загрузить обзор.",
    emptyDetail:
      "Статус защиты, установленные приложения и очищаемое место появятся только после соответствующих сборов. Процент безопасности не показывается.",
    metricComputer: "Состояние компьютера",
    metricProtection: "Статус защиты",
    metricLastScan: "Последнее сканирование",
    metricDetections: "Открытые находки",
    metricDisk: "Место на диске",
    metricApps: "Установленные приложения",
    metricCleanable: "Очищаемое место",
    metricLoad: "Нагрузка системы",
    statusPartial: "Частичные данные из сканирований или с этого компьютера",
    statusUnavailable: "Данных пока нет",
    lastScanLine: "{status}: проверено {checked}, пропущено {skipped}",
    detectionsLine: "Сохранённых находок: {count}",
    diskLine: "{name}: свободно {free} из {total} байт",
  },
  settings: {
    title: "Настройки",
    description:
      "Значения хранятся в локальной базе SQLite. Магазин, пожертвования, обновления и подпись не настроены.",
    loadError: "Не удалось загрузить настройки.",
    saveError: "Не удалось сохранить настройки.",
    saved: "Настройки сохранены в локальной базе.",
    loadMode: "Режим нагрузки",
    loadModeHelp: "low делает самые длинные паузы между пачками файлов, balanced — короткие, performance работает без пауз.",
    historySessionLimit: "Лимит сеансов в истории",
    historyMaxAge: "Максимальный возраст истории, дни",
    language: "Язык интерфейса",
    languageRu: "Русский",
    languageEn: "English",
    languageHelp:
      "По умолчанию — русский, если язык ещё не сохраняли. Выбор пишется в локальную базу и сохраняется после перезапуска. Язык системы не подставляется.",
    save: "Сохранить настройки",
    loading: "Загрузка настроек…",
  },
  scanner: {
    confirmFull: "Подтверждаю полное сканирование всех перечисленных корней ({count}). Это может занять много времени.",
    searchFiles: "Поиск по сохранённым файлам",
    noSearchMatch: "Сохранённых файлов по этому запросу нет.",
    title: "Сканер безопасности",
    description:
      "Сканирует выбранный каталог локальным детектором. Показываются только сохранённые результаты. Полное обнаружение не обещается; Microsoft Defender не заменяется.",
    startError: "Не удалось начать обход каталога.",
    profilesTitle: "Быстрое и полное сканирование",
    profilesHelp:
      "Профили обходят только существующие корни на этом хосте. Отсутствующие пути Windows помечаются как недоступные. Пустая база индикаторов — не результат «чистого» компьютера.",
    quickScan: "Быстрое сканирование",
    fullScan: "Полное сканирование",
    scanDirectory: "Сканировать каталог",
    scanning: "Сканирование: {path}",
    paused:
      "Сканирование на паузе. Контрольная точка сохранена; «Продолжить» идёт с неё.",
    emptyDetail:
      "Выберите каталог для сканирования. Показываются только сохранённые результаты, без образцов находок.",
    sessionLine:
      "Сеанс {status}: проверено файлов {checked}, пропущено {skipped}.",
    threatMissing:
      "Результаты детекции для этого сеанса не сохранены. Находки не выдумываются.",
    threatAnalyzed:
      "Проанализировано файлов: {analyzed}, пропущено: {skipped}, повреждённых PE: {corrupt}.",
    authenticodeLine:
      "Authenticode: {authenticode}. Правила YARA установлены: {yara}. База индикаторов установлена: {indicators}. Версия {version}. Лицензия {license}.",
    storedFindings: "Сохранённые находки",
    noFindings:
      "Для этого сеанса находок нет. Это не утверждение, что файлы чистые.",
    findingLine:
      "{wording} {path}. Серьёзность {severity}, уверенность {confidence}. Источник {source}.",
  },
  disk: {
    title: "Анализ диска",
    description:
      "Анализ одного выбранного каталога. Смонтированные ФС ниже читаются с этого хоста. Размеры файлов — только из этого обхода.",
    startError: "Не удалось начать анализ каталога.",
    mountsTitle: "Смонтированные файловые системы",
    mountsEmpty: "Размеры смонтированных ФС с этого хоста недоступны.",
    mountsLoading:
      "Смонтированные ФС ещё не прочитаны. Буквы дисков Windows не показываются.",
    mountUsed: "{fs}: занято {used}, свободно {free} из {total} байт",
    useMount: "Взять {path}",
    analyze: "Анализировать каталог",
    walking: "Обход: {path}",
    paused:
      "Сканирование на паузе. Контрольная точка сохранена; «Продолжить» идёт с неё.",
    emptyDetail:
      "Укажите абсолютный путь к каталогу для обхода реальных файлов. Размеры дисков появятся после завершения обхода.",
    sessionLine:
      "Сеанс {status}: проверено файлов {checked}, пропущено {skipped}.",
    totalSize: "Суммарный размер проверенных файлов: {bytes} байт.",
    allocated: "Выделенный размер: {bytes} байт",
    allocatedMissing: "Выделенный размер: не для всех файлов доступен",
    detectorNote:
      "Локальный детектор есть. Этот обход не классифицирует файлы как угрозы. Сканер безопасности хранит находки отдельно. Пустая база индикаторов — не «чистый» компьютер.",
    folderNav: "Навигация по папкам",
    folderNavHelp:
      "Спуск по сохранённым итогам папок этого обхода. «Назад» — на уровень выше. Папки вне обхода не выдумываются. «Взять для анализа» заполняет поле пути.",
    back: "Назад",
    walkRoot: "Корень обхода",
    currentFolder: "Текущая папка: {path}",
    entireWalk: "(весь результат обхода)",
    noChildFolders: "Под этой папкой нет сохранённых дочерних каталогов.",
    noCheckedFiles: "Для этого обхода нет сохранённых проверенных файлов.",
    openFolder: "Открыть {path}",
    useForAnalyze: "Взять для анализа",
    filesLabel: "{count} файлов",
    fileLabel: "1 файл",
    byExtension: "Размер по расширениям",
    searchFiles: "Поиск по файлам и дубликатам",
    sortFiles: "Сортировка списка файлов",
    sortSize: "Размер",
    sortModified: "Время изменения",
    sortName: "Имя",
    duplicates: "Дубликаты",
    duplicatesHelp:
      "Группы строятся по размеру, затем по SHA-256. Жёсткие ссылки с одной идентичностью не увеличивают «лишние» байты. Удаление дубликатов здесь не выполняется. Поиск и фильтр текущей папки действуют. Освобождаемые байты — сумма wasted по показанным группам; ничего не удаляется само.",
    noDuplicates: "В этом обходе групп дубликатов не найдено.",
    noDuplicatesMatch: "Нет групп дубликатов по текущему поиску.",
    groupsLine:
      "Групп: {count}, можно освободить {bytes} байт по показанным группам.",
    groupPaths:
      "Путей: {members}, по {size} байт, лишних {wasted} байт{hardlink}. SHA-256 {hash}…",
    hardlinkOnly: " (только жёсткие ссылки)",
    largestFiles: "Крупнейшие файлы",
    largestFilesHelp:
      "В таблице {listed} из {stored} сохранённых путей, сначала крупные. Поиск, сортировка и фильтр папки применяются к этому списку.",
    noSearchMatch: "Нет файлов по текущему поиску.",
    noFilesInFolder: "Под текущим фильтром папки нет файлов в списке.",
    appGroups: "Группы приложений",
    groupingMissing:
      "Группировка для этого сеанса не сохранена. Группы приложений не выдумываются.",
    groupingSummary:
      "Записей приложений: {count}. Порог включения: {threshold}. Совпадение имени само по себе файлы не объединяет.",
    unavailableSignals: "Недоступные сигналы: {signals}.",
    noGroups: "Из доступных сигналов группы приложений не сформированы.",
    groupSummary:
      "{name}: файлов {members}, {bytes} байт, уверенность группы {confidence}{primary}. Конфиг {config}, кэш {cache}, журналы {logs}.",
    memberLine:
      "{path} — уверенность {confidence}, {bytes} байт{signals}",
    possibleLinks: "Возможные связи, не включены",
    possibleLinksHelp:
      "Эти пути не входят в итоги групп и не сливаются автоматически.",
    possibleLinkLine:
      "{path} → {name}: уверенность {confidence}. {reason}{signals}",
  },
  monitor: {
    title: "Монитор системы",
    description:
      "Строки берутся из источников, которые есть на этом хосте. Недоступный Windows-источник помечается отдельно. Процессы здесь не останавливаются.",
    tabProcesses: "Процессы",
    tabStartup: "Автозагрузка",
    tabServices: "Службы",
    tabTasks: "Планировщик",
    tabNetwork: "Сеть",
    hostNote: "{host}. Процессы на этой странице не останавливаются.",
    searchProcesses: "Поиск процессов",
    processesUnavailable:
      "Список процессов на этом хосте недоступен. Образцы процессов не показываются.",
    noProcessMatch: "Нет процессов по текущему поиску.",
    pid: "PID",
    name: "Имя",
    parent: "Родитель",
    memory: "Память",
    path: "Путь",
    cpu: "ЦП",
    started: "Запущен",
    notMeasured: "не измерено",
    searchRows: "Поиск по строкам",
    noRows: "Для этого источника строк нет.",
    source: "Источник",
    detail: "Подробности",
    emptyDetail:
      "Мониторинг ещё не загружен. Образцы процессов и нагрузки не показываются.",
  },
  cleanup: {
    title: "Очистка",
    description:
      "Сначала превью: число, размер, расположение, категория и последствия. Удаление только по подтверждённым путям.",
    previewError: "Не удалось выполнить превью очистки.",
    preview: "Превью каталога",
    emptyDetail:
      "Категории пусты, пока превью реального каталога не найдёт файлы. Размеры «мусора» не оцениваются наугад.",
    categoryLine:
      "{label}: файлов {count}, {bytes} байт{location}. {consequence}{limitation}",
    location: ", расположение {path}",
    confirmDelete: "Подтверждаю удаление выбранных путей из превью",
    deleteSelected: "Удалить выбранные пути",
    resultLine:
      "Удалено файлов: {deleted}, байт: {bytes}. Ошибок: {failed}.",
    catTemporary: "Временные файлы",
    catTemporaryConsequence: "Удаляет файлы с именами, оканчивающимися на .tmp или .temp.",
    catBrowser: "Кэш браузера",
    catBrowserConsequence:
      "Удаляет файлы кэша в реально найденной папке кэша браузера.",
    catAppCache: "Кэш приложений",
    catAppCacheConsequence: "Удаляет файлы в реально найденной папке кэша.",
    catLogs: "Журналы",
    catLogsConsequence: "Удаляет файлы с именами, оканчивающимися на .log.",
    catRecycle: "Корзина",
    catRecycleConsequence: "Эта сборка корзину не очищает.",
    catRecycleLimit:
      "Очистка корзины требует документированных Windows API и здесь не выполняется.",
    catInstallers: "Старые установщики",
    catInstallersConsequence:
      "Удаляет установщики с именами, оканчивающимися на .msi или .msix.",
    catDumps: "Дампы сбоев",
    catDumpsConsequence: "Удаляет файлы с именами, оканчивающимися на .dmp или .mdmp.",
    catUpdates: "Временные файлы обновлений",
    catUpdatesConsequence: "Файлы системных обновлений это приложение не удаляет.",
    catUpdatesLimit:
      "Временные файлы обновлений остаются в списке как не удаляемые этим приложением.",
  },
  quarantine: {
    title: "Карантин",
    description:
      "Карантин копирует файл, проверяет SHA-256 и удаляет оригинал только после совпадения копии и вашего подтверждения.",
    quarantineError: "Файл не помещён в карантин.",
    filePath: "Путь к файлу",
    reason: "Причина",
    confirmQuarantine:
      "Подтверждаю: оригинал можно удалить после проверенной копии в карантине",
    quarantineFile: "В карантин",
    emptyDetail: "В карантине нет файлов. Образцы не показываются.",
    storeDir: "Каталог хранилища карантина: {path}",
    itemLine: "{path} — {reason}. Хеш {hash}. Статус {status}. Время {time}.",
    storedCopy: "Сохранённая копия: {path}",
    originalRemoved: "Оригинал удалён: {removed}. Изоляция завершена: {isolated}.",
    isolationIncomplete:
      "Изоляция не завершена. Оригинальный файл всё ещё на месте.",
    checkIntegrity: "Проверить целостность",
    confirmRestore: "Подтверждаю восстановление",
    confirmOverwrite: "Подтверждаю перезапись, если путь занят",
    restore: "Восстановить",
    restoreBlocked:
      "Восстановление заблокировано: копия больше не совпадает с записанным хешем.",
    confirmDelete: "Подтверждаю безвозвратное удаление",
    deletePermanently: "Удалить навсегда",
  },
  history: {
    title: "История",
    description:
      "История сканирований, находок, очистки и карантина читается из локальной базы в пределах сохранённых лимитов хранения.",
    limitsLine: "Лимит сеансов {sessions}. Максимальный возраст {days} дн.",
    emptyDetail:
      "В текущем окне хранения нет записей сканирований, находок, очистки или карантина. Пустая база не показывается как завершённое сканирование.",
    loadingDetail: "История ещё не загружена. Образцы сеансов не показываются.",
    scans: "Сканирования",
    detections: "Находки",
    cleanup: "Очистка",
    quarantine: "Карантин",
    noScans: "В этом окне нет сохранённых сеансов сканирования.",
    noDetections: "В этом окне нет сохранённых находок.",
    noCleanups: "В этом окне нет сохранённых записей очистки.",
    noQuarantines: "В этом окне нет сохранённых записей карантина.",
    scanLine:
      "{kind} {status}: проверено {checked}, пропущено {skipped}, начало {started}{error}",
    detectionLine:
      "{wording} {path}. Серьёзность {severity}, уверенность {confidence}.",
    cleanupLine:
      "{category} {status}, начало {started}{deleted}{bytes}",
    quarantineLine: "{path} — {reason}. Статус {status}. Время {time}.",
  },
  apps: {
    title: "Приложения",
    description:
      "Установленные приложения показываются только из сохранённых записей удаления. Деинсталлятор здесь не запускается.",
    readUninstall: "Прочитать записи удаления",
    emptyApps:
      "Сохранённых установленных приложений нет. Образцы программ не показываются.",
    loadingDetail:
      "Список приложений ещё не загружен. Образцы программ не показываются.",
    appLine: "{name}{publisher}{version}. Источник {source}.{location}",
    noInstallLocation: " Путь установки неизвестен.",
    listResiduals: "Показать остаточные пути",
    residualsTitle: "Остаточные пути: {name}",
    noResiduals: "Остаточные пути не найдены.",
  },
};

export const catalogs: Record<Locale, Messages> = { en, ru };

export function isLocale(value: string): value is Locale {
  return value === "ru" || value === "en";
}

/** Default UI language when nothing is stored yet. Documented product choice; not OS locale. */
export const DEFAULT_LOCALE: Locale = "ru";

export function formatMessage(
  template: string,
  vars: Record<string, string | number> = {},
): string {
  return template.replace(/\{(\w+)\}/g, (_, key: string) => {
    const value = vars[key];
    return value === undefined || value === null ? "" : String(value);
  });
}
