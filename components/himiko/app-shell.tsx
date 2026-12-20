'use client'

import { useState } from 'react'
import { Chat } from './chat'
import { ProjectCtx } from './kit'
import { ConnectionsScreen } from './connections'
import { SettingsScreen } from './settings'
import { Tools } from './tools'

type View = 'chat' | 'tools' | 'models' | 'settings'

/** El chat es la pantalla principal; lo demás se abre desde el menú y vuelve siempre al chat. */
export function AppShell() {
  const [view, setView] = useState<View>('chat')
  const [project, setProject] = useState<string | null>(null)
  const back = () => setView('chat')

  return (
    <ProjectCtx.Provider value={{ id: project, set: setProject }}>
      <div className="h-dvh overflow-hidden">
        {/* El chat permanece montado para no perder la conversación ni cortar una respuesta en curso. */}
        <div className={view === 'chat' ? 'h-full' : 'hidden'}><Chat onNavigate={setView} /></div>
        {view === 'tools' && <Tools onBack={back} />}
        {view === 'models' && <ConnectionsScreen onBack={back} />}
        {view === 'settings' && <SettingsScreen onBack={back} />}
      </div>
    </ProjectCtx.Provider>
  )
}
