import {
  Boxes, Code2, FolderGit2, FolderKanban, FolderOpen, Home, KeyRound,
  MessagesSquare, Radar, Settings, Sparkles, SquareTerminal, Smartphone, Users, type LucideIcon,
} from 'lucide-react'

export type Screen = {
  id: string
  label: string
  icon: LucideIcon
  phase: number
  description: string
  features: string[]
}

export const SCREENS: Screen[] = [
  { id: 'home', label: 'Home', icon: Home, phase: 1, description: 'Panel general del estado real de la aplicación.', features: [] },
  { id: 'chat', label: 'AI Chat', icon: MessagesSquare, phase: 3, description: 'Conversaciones persistentes con streaming y cancelación.', features: ['Historial y carpetas', 'Markdown y bloques de código', 'Adjuntos', 'Regenerar y exportar'] },
  { id: 'scanner', label: 'Model Scanner', icon: Radar, phase: 3, description: 'Consulta catálogos oficiales; lo que no se pueda confirmar se muestra como desconocido.', features: ['Escanear modelos', 'Filtros gratuitos / pago / disponibles', 'Favoritos'] },
  { id: 'auto', label: 'Auto AI', icon: Sparkles, phase: 3, description: 'Elige modelo por coste, velocidad y capacidades.', features: ['AUTO / FREE ONLY / FASTEST', 'BEST QUALITY / CODING / REASONING'] },
  { id: 'multi', label: 'Multi AI', icon: Boxes, phase: 3, description: 'Misma pregunta a varios modelos con paneles independientes.', features: ['Latencia por panel', 'Coste estimado', 'Continuar con un modelo'] },
  { id: 'team', label: 'AI Team', icon: Users, phase: 6, description: 'Equipos de agentes con roles, permisos y aprobación de cambios.', features: ['Equipos personalizados', 'Evitar conflictos de archivos', 'Registro de modificaciones'] },
  { id: 'projects', label: 'Projects', icon: FolderKanban, phase: 4, description: 'Proyectos, ZIP, árbol de directorios y restauración de versiones.', features: ['Crear / importar / exportar', 'Búsqueda en archivos', 'Storage Access Framework'] },
  { id: 'files', label: 'File Manager', icon: FolderOpen, phase: 4, description: 'Gestión de archivos y extracción de texto para contexto de IA.', features: ['PDF, DOCX, XLSX, código', 'Solo archivos autorizados'] },
  { id: 'editor', label: 'Code Editor', icon: Code2, phase: 5, description: 'Editor con pestañas, buscar/reemplazar y guardado automático.', features: ['CodeMirror / Monaco', 'Resaltado multi-lenguaje'] },
  { id: 'github', label: 'GitHub', icon: FolderGit2, phase: 7, description: 'OAuth Device Flow, repositorios, PRs y Actions.', features: ['Clone / commit / push', 'Ramas y diferencias', 'Descargar artefactos'] },
  { id: 'terminal', label: 'Terminal', icon: SquareTerminal, phase: 8, description: 'Terminal aislada por proyecto con comandos permitidos.', features: ['Detección de capacidades del dispositivo', 'Cancelar procesos'] },
  { id: 'apk', label: 'APK Builder', icon: Smartphone, phase: 9, description: 'Compilación remota con GitHub Actions; solo se declara un APK tras verificar el artefacto.', features: ['Build debug / release', 'Logs', 'Firma con GitHub Secrets'] },
  { id: 'api', label: 'API Manager', icon: KeyRound, phase: 2, description: 'Claves cifradas con Android Keystore, nunca en texto plano.', features: ['Varias claves por proveedor', 'Comprobar autenticación y cuota', 'Claves enmascaradas'] },
  { id: 'settings', label: 'Settings', icon: Settings, phase: 10, description: 'Preferencias, notificaciones y gestión de datos.', features: ['Notificaciones', 'Exportar / eliminar datos'] },
]

