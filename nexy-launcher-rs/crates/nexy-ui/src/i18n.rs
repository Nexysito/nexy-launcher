//! Spanish/English strings for the interface.
//!
//! Keys are plain `&'static str` so a missing translation falls back to the key
//! instead of panicking.

use nexy_core::settings::Language;

macro_rules! tr {
    ($en:expr, $en_text:expr, $es_text:expr) => {
        if $en {
            $en_text
        } else {
            $es_text
        }
    };
}

/// Translates a key for the given language.
pub fn t(lang: &Language, key: &'static str) -> &'static str {
    let en = matches!(lang, Language::English);
    match key {
        // Navigation
        "nav.home" => tr!(en, "Home", "Inicio"),
        "nav.instances" => tr!(en, "Instances", "Instancias"),
        "nav.mods" => tr!(en, "Mods", "Mods"),
        "nav.servers" => tr!(en, "Servers", "Servidores"),
        "nav.content" => tr!(en, "Content", "Contenido"),
        "nav.console" => tr!(en, "Console", "Consola"),
        "nav.assistant" => tr!(en, "Assistant", "Asistente IA"),
        "nav.settings" => tr!(en, "Settings", "Ajustes"),
        "nav.accounts" => tr!(en, "Accounts", "Cuentas"),

        // Common
        "common.play" => tr!(en, "Play", "Jugar"),
        "common.stop" => tr!(en, "Stop", "Detener"),
        "common.add" => tr!(en, "Add", "Añadir"),
        "common.delete" => tr!(en, "Delete", "Eliminar"),
        "common.save" => tr!(en, "Save", "Guardar"),
        "common.cancel" => tr!(en, "Cancel", "Cancelar"),
        "common.open_folder" => tr!(en, "Open folder", "Abrir carpeta"),
        "common.refresh" => tr!(en, "Refresh", "Actualizar"),
        "common.search" => tr!(en, "Search", "Buscar"),
        "common.install" => tr!(en, "Install", "Instalar"),
        "common.enable" => tr!(en, "Enable", "Activar"),
        "common.disable" => tr!(en, "Disable", "Desactivar"),
        "common.loading" => tr!(en, "Loading…", "Cargando…"),
        "common.ready" => tr!(en, "Ready", "Listo"),
        "common.none" => tr!(en, "None", "Ninguno"),
        "common.close" => tr!(en, "Close", "Cerrar"),
        "common.download" => tr!(en, "Download", "Descargar"),
        "common.create" => tr!(en, "Create", "Crear"),
        "common.name" => tr!(en, "Name", "Nombre"),
        "common.version" => tr!(en, "Version", "Versión"),
        "common.loader" => tr!(en, "Loader", "Cargador"),
        "common.port" => tr!(en, "Port", "Puerto"),
        "common.memory" => tr!(en, "Memory", "Memoria"),
        "common.language" => tr!(en, "Language", "Idioma"),
        "common.theme" => tr!(en, "Theme", "Tema"),
        "common.account" => tr!(en, "Account", "Cuenta"),
        "common.active" => tr!(en, "Active", "Activa"),
        "common.guest" => tr!(en, "Guest", "Invitado"),
        "common.status" => tr!(en, "Status", "Estado"),
        "common.error" => tr!(en, "Error", "Error"),
        "common.success" => tr!(en, "Done", "Hecho"),
        "common.players" => tr!(en, "Players", "Jugadores"),
        "common.online" => tr!(en, "Online", "En línea"),
        "common.offline" => tr!(en, "Offline", "Sin conexión"),
        "common.remove" => tr!(en, "Remove", "Quitar"),
        "common.unknown" => tr!(en, "Unknown", "Desconocido"),
        "common.toggle_sidebar" => tr!(en, "Toggle sidebar", "Cambiar barra lateral"),
        "common.never" => tr!(en, "Never", "Nunca"),
        "common.yes" => tr!(en, "Yes", "Sí"),
        "common.no" => tr!(en, "No", "No"),
        "common.browse" => tr!(en, "Browse…", "Examinar…"),
        "common.apply" => tr!(en, "Apply", "Aplicar"),
        "common.select" => tr!(en, "Select", "Seleccionar"),
        "common.path" => tr!(en, "Path", "Ruta"),
        "common.folder" => tr!(en, "Folder", "Carpeta"),
        "common.edit" => tr!(en, "Edit", "Editar"),
        "common.backup" => tr!(en, "Back up", "Copiar"),
        "common.auto" => tr!(en, "Auto", "Auto"),
        "common.installing" => tr!(en, "Installing…", "Instalando…"),
        "common.optional" => tr!(en, "Optional", "Opcional"),

        // App shell
        "app.tagline" => tr!(en, "Minecraft, your way", "Minecraft, a tu manera"),
        "app.welcome" => tr!(en, "Welcome back", "Bienvenido de nuevo"),
        "app.busy" => tr!(en, "Working…", "Trabajando…"),
        "app.java_missing" => tr!(
            en,
            "No compatible Java found. Install Java or set its path in Settings.",
            "No se encontró un Java compatible. Instala Java o indica su ruta en Ajustes."
        ),
        "app.no_account" => tr!(
            en,
            "Add an account to start playing.",
            "Añade una cuenta para empezar a jugar."
        ),
        "app.no_instance" => tr!(
            en,
            "Create an instance to start playing.",
            "Crea una instancia para empezar a jugar."
        ),
        "app.update_available" => tr!(en, "New launcher version", "Nueva versión del launcher"),
        "app.update_download" => tr!(en, "Download", "Descargar"),
        "app.update_dismiss" => tr!(en, "Dismiss", "Descartar"),
        "common.copy" => tr!(en, "Copy", "Copiar"),
        "app.playing" => tr!(en, "Minecraft is running", "Minecraft en ejecución"),
        "app.stopped" => tr!(en, "Minecraft stopped", "Minecraft detenido"),
        "app.stopping" => tr!(en, "Stopping Minecraft…", "Deteniendo Minecraft…"),

        // Home
        "home.title" => tr!(en, "Main panel", "Panel principal"),
        "home.subtitle" => tr!(
            en,
            "Everything you need to launch Minecraft.",
            "Todo lo que necesitas para lanzar Minecraft."
        ),
        "home.playing_as" => tr!(en, "Playing as", "Jugando como"),
        "home.quick_play" => tr!(en, "Quick play", "Juego rápido"),
        "home.instances_count" => tr!(en, "Instances", "Instancias"),
        "home.mods_count" => tr!(en, "Mods", "Mods"),
        "home.servers_count" => tr!(en, "Servers", "Servidores"),
        "home.recent" => tr!(en, "Recent instances", "Instancias recientes"),
        "home.latest_release" => tr!(en, "Latest release", "Última versión"),
        "home.dashboard_stats" => tr!(en, "Your play dashboard", "Tu resumen de juego"),
        "home.total_playtime" => tr!(en, "Total playtime", "Tiempo total jugado"),
        "home.favorite_instance" => tr!(en, "Most played instance", "Instancia favorita"),
        "home.installed_mods" => tr!(en, "Installed mods", "Mods instalados"),
        "home.java_session" => tr!(en, "Java / session", "Java / sesión"),
        "home.no_favorite" => tr!(en, "No playtime yet", "Aún sin partidas"),
        "home.session_active" => tr!(en, "Session active", "Sesión activa"),
        "home.get_started" => tr!(en, "Get started", "Primeros pasos"),
        "home.create_instance" => tr!(en, "Create instance", "Crear instancia"),
        "home.add_account" => tr!(en, "Add account", "Añadir cuenta"),
        "home.selected_instance" => tr!(en, "Selected instance", "Instancia seleccionada"),
        "home.no_selection" => tr!(en, "No instance selected", "Sin instancia seleccionada"),

        // Instances
        "instances.title" => tr!(en, "Instances", "Instancias"),
        "instances.subtitle" => tr!(
            en,
            "Separate worlds, mods and settings per profile.",
            "Mundos, mods y ajustes separados por perfil."
        ),
        "instances.new" => tr!(en, "New instance", "Nueva instancia"),
        "instances.name" => tr!(en, "Instance name", "Nombre de la instancia"),
        "instances.game_version" => tr!(en, "Game version", "Versión del juego"),
        "instances.loader" => tr!(en, "Mod loader", "Cargador de mods"),
        "instances.loader_version" => tr!(en, "Loader version", "Versión del cargador"),
        "instances.description" => tr!(en, "Description", "Descripción"),
        "instances.created" => tr!(en, "Created", "Creada"),
        "instances.last_played" => tr!(en, "Last played", "Última partida"),
        "instances.empty" => tr!(
            en,
            "No instances yet. Create your first one.",
            "Todavía no hay instancias. Crea la primera."
        ),
        "instances.delete_confirm" => tr!(
            en,
            "Delete this instance? Only the profile entry is removed; the folder stays on disk.",
            "¿Eliminar esta instancia? Solo se borra el perfil; la carpeta se conserva en el disco."
        ),
        "instances.count" => tr!(en, "instance(s)", "instancia(s)"),
        "instances.details" => tr!(en, "Instance details", "Detalles de la instancia"),
        "instances.back_to_list" => tr!(en, "Back to Instances", "Volver a Instancias"),
        "instances.tab_content" => tr!(en, "Content", "Contenido"),
        "instances.tab_worlds" => tr!(en, "Worlds / Screenshots", "Mundos / Capturas"),
        "instances.tab_logs" => tr!(en, "Logs", "Logs"),
        "instances.tab_settings" => tr!(en, "Instance Settings", "Ajustes de Instancia"),
        "instances.playtime" => tr!(en, "Time played", "Tiempo jugado"),
        "instances.quick_actions" => tr!(en, "Quick actions", "Acciones rápidas"),
        "instances.duplicate" => tr!(en, "Duplicate", "Duplicar"),
        "instances.add_content" => tr!(en, "+ Add content", "+ Añadir contenido"),
        "instances.backup_quick" => tr!(en, "Create quick backup", "Crear backup rápido"),
        "instances.open_log" => tr!(en, "Open latest.log", "Abrir latest.log"),
        "instances.edit" => tr!(en, "Instance settings", "Ajustes de la instancia"),
        "instances.override_memory" => tr!(
            en,
            "Custom memory for this instance",
            "Memoria propia para esta instancia"
        ),
        "instances.override_resolution" => tr!(
            en,
            "Custom resolution for this instance",
            "Resolución propia para esta instancia"
        ),
        "instances.override_java" => tr!(
            en,
            "Custom Java for this instance",
            "Java propio para esta instancia"
        ),
        "instances.use_global" => tr!(
            en,
            "Uses the global settings",
            "Usa los ajustes globales"
        ),
        "instances.loader_version_required" => tr!(
            en,
            "Set a loader version or use Auto before creating the instance.",
            "Indica una versión del cargador o usa Auto antes de crear la instancia."
        ),
        "instances.loader_not_needed" => tr!(
            en,
            "Vanilla does not need a loader version.",
            "Vanilla no necesita una versión de cargador."
        ),
        "instances.auto_version" => tr!(
            en,
            "Detect latest loader version",
            "Detectar última versión del cargador"
        ),
        "instances.cover" => tr!(en, "Cover image path", "Ruta de la portada"),
        "instances.import" => tr!(en, "Import instances", "Importar instancias"),
        "instances.export" => tr!(en, "Export as modpack", "Exportar como modpack"),
        "instances.import_modpack" => tr!(en, "Import modpack (.mrpack/.zip)", "Importar modpack (.mrpack/.zip)"),
        "instances.scan_others" => tr!(en, "Scan other launchers", "Buscar en otros launchers"),
        "instances.no_others" => tr!(en, "No instances found in other launchers.", "No se encontraron instancias en otros launchers."),
        "instances.optimize_fps" => tr!(en, "Optimize FPS (1 click)", "Optimizar FPS (1 clic)"),
        "instances.performance_bundle" => tr!(en, "Install performance mod bundle", "Instalar mods esenciales de rendimiento"),
        "instances.performance_bundle_on_create" => tr!(en, "Install performance bundle after creating", "Instalar el combo de rendimiento al crear"),
        "instances.optimize_on_create" => tr!(en, "Apply optimized JVM flags on creation", "Aplicar flags JVM optimizados al crear"),
        "instances.performance_loader_required" => tr!(en, "Choose Fabric, Quilt, Forge or NeoForge to install the performance bundle.", "El combo de rendimiento requiere Fabric, Quilt, Forge o NeoForge."),
        "instances.save_global_template" => tr!(en, "Save global controls template", "Guardar plantilla global de controles"),
        "instances.apply_global_template" => tr!(en, "Apply template", "Aplicar plantilla"),
        "instances.apply_global_to_others" => tr!(en, "Apply to other instances", "Aplicar a otras instancias"),
        "instances.template_saved" => tr!(en, "Global options and server-list template saved.", "Plantilla global de opciones y servidores guardada."),
        "instances.template_applied" => tr!(en, "Global template applied to {count} instance(s).", "Plantilla global aplicada a {count} instancia(s)."),
        "instances.template_applied_one" => tr!(en, "Global template applied to this instance.", "Plantilla global aplicada a esta instancia."),
        "instances.template_missing" => tr!(en, "Save a global template first.", "Guarda primero una plantilla global."),
        "instances.global_templates" => tr!(en, "Global controls and server list", "Controles y lista de servidores globales"),
        "instances.template_hint" => tr!(en, "Save options.txt and servers.dat from the selected instance, then apply them to others.", "Guarda options.txt y servers.dat de la instancia seleccionada y aplícalos a las demás."),
        "settings.auto_apply_global_templates" => tr!(en, "Apply global controls and server list to new instances", "Aplicar controles y lista de servidores globales a nuevas instancias"),

        // Mods
        "mods.title" => tr!(en, "Mods", "Mods"),
        "mods.subtitle" => tr!(
            en,
            "Search Modrinth or manage the jars already installed.",
            "Busca en Modrinth o gestiona los jars ya instalados."
        ),
        "mods.instance" => tr!(en, "Instance", "Instancia"),
        "mods.scan" => tr!(en, "Rescan", "Reescanear"),
        "mods.empty" => tr!(
            en,
            "No mods installed in this instance.",
            "No hay mods instalados en esta instancia."
        ),
        "mods.name" => tr!(en, "Mod", "Mod"),
        "mods.version" => tr!(en, "Version", "Versión"),
        "mods.file" => tr!(en, "File", "Archivo"),
        "mods.size" => tr!(en, "Size", "Tamaño"),
        "mods.total" => tr!(en, "Total", "Total"),
        "mods.invalid" => tr!(en, "Without metadata", "Sin metadatos"),
        "mods.search_placeholder" => tr!(en, "Search mods…", "Buscar mods…"),
        "mods.search_modpack_placeholder" => tr!(en, "Search Modpacks…", "Buscar Modpacks…"),
        "mods.search_shader_placeholder" => tr!(en, "Search shader packs…", "Buscar shaders…"),
        "mods.search_resource_placeholder" => tr!(en, "Search resource packs…", "Buscar paquetes de recursos…"),
        "mods.no_results" => tr!(en, "No results.", "Sin resultados."),
        "mods.searching" => tr!(en, "Searching Modrinth…", "Buscando en Modrinth…"),
        "mods.requires_instance" => tr!(
            en,
            "Select an instance to manage its mods.",
            "Selecciona una instancia para gestionar sus mods."
        ),
        "mods.install_deps" => tr!(
            en,
            "Required dependencies are installed automatically.",
            "Las dependencias obligatorias se instalan automáticamente."
        ),
        "mods.delete_confirm" => tr!(
            en,
            "Delete this mod file from disk?",
            "¿Eliminar este archivo de mod del disco?"
        ),
        "mods.downloads" => tr!(en, "downloads", "descargas"),
        "mods.author" => tr!(en, "Author", "Autor"),
        "mods.installing" => tr!(
            en,
            "Installing mod and dependencies…",
            "Instalando mod y dependencias…"
        ),
        "mods.check_updates" => tr!(en, "Check updates", "Buscar actualizaciones"),
        "mods.no_updates" => tr!(en, "Everything is up to date.", "Todo está actualizado."),
        "mods.updates_available" => tr!(en, "update(s)", "actualización(es)"),
        "mods.update_to" => tr!(en, "update to", "actualizar a"),
        "mods.details" => tr!(en, "Details", "Detalles"),
        "mods.project_type" => tr!(en, "Content type", "Tipo de contenido"),
        "mods.type_mods" => tr!(en, "Mods", "Mods"),
        "mods.type_modpacks" => tr!(en, "Modpacks", "Modpacks"),
        "mods.type_shaders" => tr!(en, "Shaders", "Shaders"),
        "mods.type_resource_packs" => tr!(en, "Resource packs", "Paquetes de recursos"),
        "mods.filters" => tr!(en, "Filters", "Filtros"),
        "mods.sort" => tr!(en, "Sort by", "Ordenar por"),
        "mods.sort_relevance" => tr!(en, "Relevance", "Relevancia"),
        "mods.sort_downloads" => tr!(en, "Downloads", "Descargas"),
        "mods.sort_newest" => tr!(en, "Newest", "Más recientes"),
        "mods.sort_updated" => tr!(en, "Recently updated", "Actualizados"),
        "mods.categories" => tr!(en, "Categories", "Categorías"),
        "mods.version_filter" => tr!(en, "Minecraft version", "Versión de Minecraft"),
        "mods.filter_instance_version" => tr!(en, "Filter by selected instance", "Filtrar por instancia seleccionada"),
        "mods.loader_filter" => tr!(en, "Loader", "Cargador"),
        "mods.any" => tr!(en, "Any", "Cualquiera"),
        "mods.compatible" => tr!(en, "Compatible", "Compatible"),
        "mods.create_instance_from_pack" => tr!(en, "Create instance", "Crear instancia"),
        "mods.modpack_installed" => tr!(en, "Modpack downloaded and instance created.", "Modpack descargado e instancia creada."),
        "mods.modpack_hint" => tr!(en, "Installing a Modpack downloads it and creates a new instance.", "Instalar un Modpack lo descarga y crea una instancia nueva."),
        "mods.category_optimization" => tr!(en, "Optimization", "Optimización"),
        "mods.category_technology" => tr!(en, "Technology", "Tecnología"),
        "mods.category_magic" => tr!(en, "Magic", "Magia"),
        "mods.category_adventure" => tr!(en, "Adventure", "Aventura"),
        "mods.category_utility" => tr!(en, "Utility", "Utilidad"),
        "mods.category_decoration" => tr!(en, "Decoration", "Decoración"),
        "mods.category_equipment" => tr!(en, "Equipment", "Equipo"),
        "mods.category_food" => tr!(en, "Food", "Comida"),
        "mods.category_storage" => tr!(en, "Storage", "Almacenamiento"),
        "mods.category_worldgen" => tr!(en, "World generation", "Generación de mundo"),
        "mods.installed_content" => tr!(en, "Installed packs", "Paquetes instalados"),
        "mods.no_installed_content" => tr!(en, "No packs installed.", "No hay paquetes instalados."),
        "mods.enable_pack" => tr!(en, "Activate", "Activar"),
        "mods.disable_pack" => tr!(en, "Deactivate", "Desactivar"),
        "mods.delete_pack" => tr!(en, "Delete pack", "Eliminar paquete"),
        "mods.pack_active" => tr!(en, "Active", "Activo"),
        "mods.pack_inactive" => tr!(en, "Inactive", "Inactivo"),
        "mods.content_install_hint" => tr!(en, "Packs download into the selected instance. Changes take effect in Minecraft after restart.", "Los paquetes se descargan en la instancia seleccionada. Los cambios se aplican al reiniciar Minecraft."),
        "mods.content_installed" => tr!(en, "Content pack installed.", "Paquete de contenido instalado."),
        "mods.pack_deleted" => tr!(en, "Content pack deleted.", "Paquete de contenido eliminado."),

        // Servers
        "servers.title" => tr!(en, "Servers", "Servidores"),
        "servers.subtitle" => tr!(
            en,
            "Save your favourite servers and host your own.",
            "Guarda tus servidores favoritos y aloja el tuyo."
        ),
        "servers.add" => tr!(en, "Add server", "Añadir servidor"),
        "servers.address" => tr!(en, "Address", "Dirección"),
        "servers.ping_all" => tr!(en, "Ping all", "Comprobar todos"),
        "servers.empty" => tr!(
            en,
            "No saved servers yet.",
            "Todavía no hay servidores guardados."
        ),
        "servers.players" => tr!(en, "Players", "Jugadores"),
        "servers.latency" => tr!(en, "Latency", "Latencia"),
        "servers.local" => tr!(en, "Local servers", "Servidores locales"),
        "servers.new_local" => tr!(en, "New local server", "Nuevo servidor local"),
        "servers.start" => tr!(en, "Start", "Iniciar"),
        "servers.stop" => tr!(en, "Stop", "Detener"),
        "servers.download_jar" => tr!(en, "Download server.jar", "Descargar server.jar"),
        "servers.running" => tr!(en, "Running", "En marcha"),
        "servers.stopped" => tr!(en, "Stopped", "Detenido"),
        "servers.motd" => tr!(en, "MOTD", "MOTD"),
        "servers.max_players" => tr!(en, "Max players", "Jugadores máx."),
        "servers.online_mode" => tr!(en, "Online mode", "Modo online"),
        "servers.ping" => tr!(en, "Ping", "Comprobar"),
        "servers.play" => tr!(en, "Play on server", "Jugar en el servidor"),
        "servers.connect" => tr!(en, "Connect", "Conectar"),
        "servers.quick_instance" => tr!(en, "Connect using instance", "Conectar con la instancia"),
        "servers.delete_confirm" => tr!(
            en,
            "Remove this server from the list?",
            "¿Quitar este servidor de la lista?"
        ),
        "servers.local_empty" => tr!(
            en,
            "No local servers. Create one to play with friends.",
            "No hay servidores locales. Crea uno para jugar con amigos."
        ),
        "servers.local_hint" => tr!(
            en,
            "Run a vanilla server on this computer and share it with friends.",
            "Ejecuta un servidor vanilla en este equipo y compártelo con tus amigos."
        ),

        // Content
        "content.title" => tr!(en, "Content", "Contenido"),
        "content.subtitle" => tr!(
            en,
            "Resource packs, shaders, worlds and available versions.",
            "Paquetes de recursos, shaders, mundos y versiones disponibles."
        ),
        "content.resource_packs" => tr!(en, "Resource packs", "Paquetes de recursos"),
        "content.shader_packs" => tr!(en, "Shader packs", "Shaders"),
        "content.saves" => tr!(en, "Worlds", "Mundos"),
        "content.screenshots" => tr!(en, "Screenshots", "Capturas"),
        "content.versions" => tr!(en, "Available versions", "Versiones disponibles"),
        "content.releases" => tr!(en, "releases", "versiones"),
        "content.no_content" => tr!(en, "Nothing here yet.", "Todavía no hay nada aquí."),
        "content.open" => tr!(en, "Open", "Abrir"),
        "content.latest" => tr!(en, "latest", "última"),
        "content.requires_instance" => tr!(
            en,
            "Select an instance to browse its content.",
            "Selecciona una instancia para explorar su contenido."
        ),
        "content.backup_worlds" => tr!(en, "Back up worlds", "Copiar mundos"),
        "content.backing_up" => tr!(en, "Backing up worlds…", "Copiando mundos…"),
        "content.no_worlds" => tr!(
            en,
            "There are no worlds to back up yet.",
            "Todavía no hay mundos que copiar."
        ),
        "content.backups" => tr!(en, "Backups", "Copias"),
        "content.restore" => tr!(en, "Restore", "Restaurar"),
        "content.gallery" => tr!(en, "Screenshot gallery", "Galería de capturas"),
        "content.restored" => tr!(en, "Backup restored.", "Copia restaurada."),
        "console.title" => tr!(en, "Console", "Consola"),
        "console.subtitle" => tr!(en, "Live game output and crash diagnostics.", "Salida del juego en directo y diagnóstico de fallos."),
        "console.empty" => tr!(en, "No output yet. Launch a game to see it here.", "Sin salida todavía. Lanza un juego para verla aquí."),
        "console.clear" => tr!(en, "Clear", "Limpiar"),
        "console.copy" => tr!(en, "Copy log", "Copiar registro"),
        "console.upload" => tr!(en, "Share on mclo.gs", "Compartir en mclo.gs"),
        "console.analyze_ai" => tr!(en, "Analyze crash with AI", "Analizar crash con IA"),
        "console.uploading" => tr!(en, "Uploading…", "Subiendo…"),
        "console.no_log" => tr!(en, "No log to upload yet.", "Todavía no hay registro para subir."),
        "console.crash" => tr!(en, "Crash analysis", "Análisis del fallo"),
        "console.open_log" => tr!(en, "Open latest.log", "Abrir latest.log"),
        "assistant.title" => tr!(en, "AI assistant", "Asistente IA"),
        "assistant.subtitle" => tr!(en, "Ask about crashes, mods and settings.", "Pregunta por fallos, mods y ajustes."),
        "assistant.placeholder" => tr!(en, "Type your question…", "Escribe tu pregunta…"),
        "assistant.send" => tr!(en, "Send", "Enviar"),
        "assistant.no_key" => tr!(en, "Set your AI API key in Settings first.", "Configura primero tu API key de IA en Ajustes."),
        "assistant.empty" => tr!(en, "The assistant can read the last crash and console lines automatically.", "El asistente puede leer el último fallo y las líneas de consola automáticamente."),
        "assistant.thinking" => tr!(en, "Thinking…", "Pensando…"),

        // Settings
        "settings.title" => tr!(en, "Settings", "Ajustes"),
        "settings.subtitle" => tr!(
            en,
            "Tune memory, Java, appearance and integrations.",
            "Ajusta memoria, Java, apariencia e integraciones."
        ),
        "settings.memory_min" => tr!(en, "Minimum memory (GB)", "Memoria mínima (GB)"),
        "settings.memory_max" => tr!(en, "Maximum memory (GB)", "Memoria máxima (GB)"),
        "settings.resolution" => tr!(en, "Resolution", "Resolución"),
        "settings.fullscreen" => tr!(en, "Fullscreen", "Pantalla completa"),
        "settings.java_path" => tr!(en, "Java path", "Ruta de Java"),
        "settings.jvm_args" => tr!(en, "JVM arguments", "Argumentos JVM"),
        "settings.game_args" => tr!(en, "Game arguments", "Argumentos del juego"),
        "settings.minimize" => tr!(
            en,
            "Minimize launcher on launch",
            "Minimizar el launcher al lanzar"
        ),
        "settings.auto_login" => tr!(en, "Automatic login", "Inicio de sesión automático"),
        "settings.show_snapshots" => tr!(en, "Show snapshots", "Mostrar snapshots"),
        "settings.auto_backup_worlds" => tr!(en, "Back up worlds", "Copias de seguridad de mundos"),
        "settings.backup_keep" => tr!(en, "Keep", "Conservar"),
        "settings.curseforge_key" => tr!(en, "CurseForge API key", "API key de CurseForge"),
        "settings.mod_provider" => tr!(en, "Mod provider", "Proveedor de mods"),
        "settings.ai_key" => tr!(en, "AI API key", "API key de IA"),
        "settings.ai_base" => tr!(en, "AI base URL", "URL base de IA"),
        "settings.ai_model" => tr!(en, "AI model", "Modelo de IA"),
        "settings.data_dir" => tr!(en, "Data directory", "Directorio de datos"),
        "settings.community" => tr!(en, "Community", "Comunidad"),
        "settings.open_data" => tr!(en, "Open data folder", "Abrir carpeta de datos"),
        "settings.change_data" => tr!(en, "Change location…", "Cambiar ubicación…"),
        "settings.reset_data" => tr!(en, "Use default", "Usar predeterminada"),
        "settings.data_dir_hint" => tr!(
            en,
            "Choose where instances, accounts and configs are stored. This folder is kept when updating the launcher.",
            "Elige dónde se guardan instancias, cuentas y ajustes. Esta carpeta se conserva al actualizar el launcher."
        ),
        "settings.data_restart" => tr!(
            en,
            "Restart to apply the new data location.",
            "Reinicia para aplicar la nueva ubicación de datos."
        ),
        "settings.restart_now" => tr!(en, "Restart now", "Reiniciar ahora"),
        "settings.data_move_title" => tr!(en, "Move data directory", "Mover carpeta de datos"),
        "settings.data_move_body" => tr!(
            en,
            "Copy the current data to the new folder? If you choose not to, the launcher will use whatever is already in that folder (or start fresh if it is empty). Your current data is never deleted.",
            "¿Copiar los datos actuales a la nueva carpeta? Si eliges no copiar, el launcher usará lo que ya haya en esa carpeta (o empezará de cero si está vacía). Tus datos actuales nunca se borran."
        ),
        "settings.data_move_and_restart" => tr!(en, "Move data", "Mover datos"),
        "settings.data_start_fresh" => tr!(en, "Don't copy", "No copiar"),
        "settings.data_move_nested" => tr!(
            en,
            "The new folder cannot be inside the current data folder (or vice versa).",
            "La nueva carpeta no puede estar dentro de la carpeta de datos actual (ni al revés)."
        ),
        "settings.data_install_dir" => tr!(
            en,
            "Do not use the launcher installation folder: it is removed when uninstalling.",
            "No uses la carpeta de instalación del launcher: se elimina al desinstalar."
        ),
        "settings.saved" => tr!(en, "Settings saved.", "Ajustes guardados."),
        "settings.spanish" => tr!(en, "Spanish", "Español"),
        "settings.english" => tr!(en, "English", "Inglés"),
        "settings.appearance" => tr!(en, "Appearance", "Apariencia"),
        "settings.theme" => tr!(en, "Theme", "Tema"),
        "settings.behavior" => tr!(en, "Behavior", "Comportamiento"),
        "settings.advanced" => tr!(en, "Advanced", "Avanzado"),
        "settings.integrations" => tr!(en, "Integrations", "Integraciones"),
        "settings.auto_detect" => tr!(en, "Auto-detect", "Detección automática"),
        "settings.java_hint" => tr!(
            en,
            "Leave empty to detect Java automatically.",
            "Déjalo vacío para detectar Java automáticamente."
        ),

        // Accounts
        "accounts.title" => tr!(en, "Accounts", "Cuentas"),
        "accounts.subtitle" => tr!(
            en,
            "Sign in with Microsoft or create an offline profile.",
            "Inicia sesión con Microsoft o crea un perfil offline."
        ),
        "accounts.add_offline" => tr!(en, "Add offline account", "Añadir cuenta offline"),
        "accounts.offline_username" => tr!(en, "Username", "Nombre de usuario"),
        "accounts.microsoft_login" => tr!(
            en,
            "Sign in with Microsoft",
            "Iniciar sesión con Microsoft"
        ),
        "accounts.device_code" => tr!(en, "Device code", "Código de dispositivo"),
        "accounts.verification_uri" => tr!(en, "Open this page", "Abre esta página"),
        "accounts.waiting" => tr!(
            en,
            "Waiting for you to finish signing in…",
            "Esperando a que completes el inicio de sesión…"
        ),
        "accounts.remove" => tr!(en, "Remove account", "Quitar cuenta"),
        "accounts.microsoft" => tr!(en, "Microsoft", "Microsoft"),
        "accounts.offline" => tr!(en, "Offline", "Offline"),
        "accounts.invalid_username" => tr!(
            en,
            "Invalid username: 3-16 letters, digits or underscores.",
            "Nombre inválido: de 3 a 16 letras, números o guiones bajos."
        ),
        "accounts.no_accounts" => tr!(
            en,
            "No accounts yet. Add one to play.",
            "Todavía no hay cuentas. Añade una para jugar."
        ),
        "accounts.login_hint" => tr!(
            en,
            "Enter the code on the Microsoft page. This window updates automatically.",
            "Introduce el código en la página de Microsoft. Esta ventana se actualiza sola."
        ),
        "accounts.copy_code" => tr!(en, "Copy code", "Copiar código"),
        "accounts.added" => tr!(en, "Account added.", "Cuenta añadida."),
        "accounts.removed" => tr!(en, "Account removed.", "Cuenta eliminada."),

        // Toasts
        "toast.saved" => tr!(en, "Saved.", "Guardado."),
        "toast.settings_saved" => tr!(en, "Settings saved.", "Ajustes guardados."),
        "toast.data_same" => tr!(
            en,
            "That is already the current data folder.",
            "Esa ya es la carpeta de datos actual."
        ),
        "toast.data_location_set" => tr!(
            en,
            "Data location saved. Restart to apply.",
            "Ubicación guardada. Reinicia para aplicar."
        ),
        "toast.data_location_reset" => tr!(
            en,
            "Default data location restored. Restart to apply.",
            "Ubicación predeterminada restaurada. Reinicia para aplicar."
        ),
        "toast.data_copying" => tr!(en, "Copying data…", "Copiando datos…"),
        "toast.data_copied" => tr!(
            en,
            "Data copied. Restart to use the new folder.",
            "Datos copiados. Reinicia para usar la nueva carpeta."
        ),
        "toast.data_copy_failed" => tr!(
            en,
            "Could not copy the data",
            "No se pudieron copiar los datos"
        ),
        "toast.mod_installed" => tr!(en, "Mod installed.", "Mod instalado."),
        "toast.server_added" => tr!(en, "Server added.", "Servidor añadido."),
        "toast.instance_created" => tr!(en, "Instance created.", "Instancia creada."),
        "toast.instance_saved" => tr!(en, "Instance updated.", "Instancia actualizada."),
        "toast.launch_started" => tr!(en, "Launching Minecraft…", "Lanzando Minecraft…"),
        "toast.launch_failed" => tr!(en, "Launch failed.", "Error al lanzar."),
        "toast.ping_done" => tr!(en, "Servers updated.", "Servidores actualizados."),
        "toast.scan_done" => tr!(en, "Mods rescanned.", "Mods reescaneados."),
        "toast.removed" => tr!(en, "Removed.", "Eliminado."),
        "toast.server_started" => tr!(en, "Server started.", "Servidor iniciado."),
        "toast.server_stopped" => tr!(en, "Server stopped.", "Servidor detenido."),
        "toast.jar_downloaded" => tr!(en, "server.jar downloaded.", "server.jar descargado."),
        "toast.versions_loaded" => tr!(en, "Version list updated.", "Lista de versiones actualizada."),
        "toast.error" => tr!(en, "Something went wrong.", "Algo salió mal."),
        "toast.copied" => tr!(en, "Copied to the clipboard.", "Copiado al portapapeles."),

        // Dialogs
        "dialog.new_instance" => tr!(en, "New instance", "Nueva instancia"),
        "dialog.add_server" => tr!(en, "Add server", "Añadir servidor"),
        "dialog.add_account" => tr!(en, "Add account", "Añadir cuenta"),
        "dialog.confirm" => tr!(en, "Please confirm", "Confirma"),
        "dialog.delete_instance" => tr!(en, "Delete instance", "Eliminar instancia"),
        "dialog.delete_server" => tr!(en, "Delete server", "Eliminar servidor"),
        "dialog.delete_mod" => tr!(en, "Delete mod", "Eliminar mod"),
        "dialog.new_local_server" => tr!(en, "New local server", "Nuevo servidor local"),

        // Loader version picker
        "instances.loader_versions_placeholder" => tr!(
            en,
            "Select loader version",
            "Selecciona la versión del cargador"
        ),
        "instances.loader_versions_empty" => tr!(
            en,
            "No loader versions available",
            "No hay versiones de cargador disponibles"
        ),

        _ => key,
    }
}

/// Formats a translated label with a value, e.g. `Mods: 12`.
pub fn with_value(lang: &Language, key: &'static str, value: impl std::fmt::Display) -> String {
    format!("{}: {value}", t(lang, key))
}
