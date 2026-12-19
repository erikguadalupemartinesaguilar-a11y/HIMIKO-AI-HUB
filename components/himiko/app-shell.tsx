'use client'

import { useState } from 'react'
import { Bot } from 'lucide-react'
import { cn } from '@/lib/utils'
import { SCREENS } from './screens'
import { HomeDashboard } from './home-dashboard'
import { ProjectCtx } from './kit'
import { ApiManager } from './api-manager'
import { ModelScanner } from './scanner'
import { Chat } from './chat'
import { AutoAi } from './auto-ai'
import { MultiAi } from './multi-ai'
import { AiTeam } from './ai-team'
import { Projects } from './projects'
import { FileManager } from './files'
import { CodeEditor } from './editor'
import { GitHub } from './github'
import { Terminal } from './terminal'
import { ApkBuilder } from './apk-builder'
import { SettingsScreen } from './settings'

const VIEWS: Record<string, () => React.JSX.Element> = {
  chat: Chat, scanner: ModelScanner, auto: AutoAi, multi: MultiAi, team: AiTeam, projects: Projects,
  files: FileManager, editor: CodeEditor, github: GitHub, terminal: Terminal, apk: ApkBuilder, api: ApiManager, settings: SettingsScreen,
}

const MOBILE_TABS = ['home', 'chat', 'projects', 'github', 'apk']

export function AppShell() {
  const [active, setActive] = useState('home')
  const [project, setProject] = useState<string | null>(null)
  const screen = SCREENS.find((s) => s.id === active) ?? SCREENS[0]

  return (
    <div className="flex h-dvh flex-col md:flex-row">
      <aside className="hidden w-60 shrink-0 flex-col border-r border-sidebar-border bg-sidebar md:flex">
        <div className="flex items-center gap-2 px-4 py-4">
          <span className="flex size-8 items-center justify-center rounded-md bg-primary text-primary-foreground">
            <Bot className="size-4" aria-hidden />
          </span>
          <span className="text-sm font-semibold tracking-wide">HIMIKO AI HUB</span>
        </div>
        <nav aria-label="Pantallas" className="flex-1 overflow-y-auto px-2 pb-4">
          {SCREENS.map((s) => (
            <button
              key={s.id}
              onClick={() => setActive(s.id)}
              aria-current={active === s.id ? 'page' : undefined}
              className={cn(
                'flex w-full items-center gap-3 rounded-md px-3 py-2 text-sm text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground',
                active === s.id && 'bg-secondary text-foreground',
              )}
            >
              <s.icon className="size-4" aria-hidden />
              {s.label}
            </button>
          ))}
        </nav>
      </aside>

      <div className="flex min-h-0 flex-1 flex-col">
        <header className="flex items-center gap-2 border-b border-border px-4 py-3 md:hidden">
          <Bot className="size-5 text-primary" aria-hidden />
          <h1 className="text-sm font-semibold">{screen.label}</h1>
        </header>
        <main className={cn('min-h-0 flex-1 p-4 md:p-8', screen.id === 'chat' ? 'overflow-hidden' : 'overflow-y-auto')}>
          <ProjectCtx.Provider value={{ id: project, set: setProject }}>
            {screen.id === 'home' ? <HomeDashboard onNavigate={setActive} /> : (() => { const View = VIEWS[screen.id]; return <View /> })()}
          </ProjectCtx.Provider>
        </main>
        <nav aria-label="Navegación móvil" className="flex overflow-x-auto border-t border-border bg-sidebar md:hidden">
          {SCREENS.filter((s) => MOBILE_TABS.includes(s.id) || s.id === active).map((s) => (
            <button
              key={s.id}
              onClick={() => setActive(s.id)}
              aria-current={active === s.id ? 'page' : undefined}
              className={cn('flex min-w-16 flex-1 flex-col items-center gap-1 py-2 text-xs text-muted-foreground', active === s.id && 'text-primary')}
            >
              <s.icon className="size-5" aria-hidden />
              {s.label}
            </button>
          ))}
          <MoreMenu active={active} onSelect={setActive} />
        </nav>
      </div>
    </div>
  )
}

function MoreMenu({ active, onSelect }: { active: string; onSelect: (id: string) => void }) {
  return (
    <label className="flex min-w-16 flex-1 flex-col items-center gap-1 py-2 text-xs text-muted-foreground">
      <span>Más</span>
      <select
        aria-label="Más pantallas"
        value=""
        onChange={(e) => e.target.value && onSelect(e.target.value)}
        className="w-14 rounded bg-secondary text-xs"
      >
        <option value="">…</option>
        {SCREENS.filter((s) => s.id !== active).map((s) => (
          <option key={s.id} value={s.id}>{s.label}</option>
        ))}
      </select>
    </label>
  )
}
