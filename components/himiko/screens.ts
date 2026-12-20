import {
  Boxes, Code2, FolderGit2, FolderKanban, FolderOpen, Radar, Sparkles, SquareTerminal, Smartphone, Users, type LucideIcon,
} from 'lucide-react'

/** Herramientas avanzadas: viven dentro de la sección «Herramientas», fuera de la pantalla principal. */
export type Tool = { id: string; label: string; icon: LucideIcon; description: string; category: string }

export const CATEGORIES = ['Inteligencia artificial', 'Proyectos y archivos', 'Desarrollo'] as const

export const TOOLS: Tool[] = [
  { id: 'scanner', label: 'Explorador de modelos', icon: Radar, category: 'Inteligencia artificial', description: 'Consulta los modelos que ofrece cada proveedor y márcalos como favoritos.' },
  { id: 'auto', label: 'IA automática', icon: Sparkles, category: 'Inteligencia artificial', description: 'Elige el modelo según coste, velocidad y capacidades.' },
  { id: 'multi', label: 'Comparar modelos', icon: Boxes, category: 'Inteligencia artificial', description: 'Envía la misma pregunta a varios modelos y compara respuestas.' },
  { id: 'team', label: 'Equipo de IA', icon: Users, category: 'Inteligencia artificial', description: 'Varios agentes con roles distintos trabajan sobre una misma tarea.' },
  { id: 'projects', label: 'Proyectos', icon: FolderKanban, category: 'Proyectos y archivos', description: 'Crea, importa y exporta proyectos aislados entre sí.' },
  { id: 'files', label: 'Archivos', icon: FolderOpen, category: 'Proyectos y archivos', description: 'Explora y gestiona los archivos de un proyecto.' },
  { id: 'editor', label: 'Editor de código', icon: Code2, category: 'Proyectos y archivos', description: 'Edita archivos del proyecto con buscar y reemplazar.' },
  { id: 'github', label: 'GitHub', icon: FolderGit2, category: 'Desarrollo', description: 'Clona, confirma y sube cambios a tus repositorios de GitHub.' },
  { id: 'terminal', label: 'Terminal', icon: SquareTerminal, category: 'Desarrollo', description: 'Terminal controlada y aislada por proyecto.' },
  { id: 'apk', label: 'Generador de APK', icon: Smartphone, category: 'Desarrollo', description: 'Prepara la compilación de una app Android con GitHub Actions.' },
]
