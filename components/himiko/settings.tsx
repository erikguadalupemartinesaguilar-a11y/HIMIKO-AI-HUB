'use client'

import { ShieldCheck } from 'lucide-react'
import { useApi } from '@/lib/api'
import { Card, Page } from './kit'

export function SettingsScreen() {
  const { data: health, error } = useApi<{ ok: boolean; version: string }>('/health')
  return (
    <Page title="Settings" subtitle="Estado del núcleo y política de seguridad.">
      <Card title="Núcleo Rust">
        <p className="text-sm">{error ? 'Sin conexión con el núcleo.' : health ? `Conectado · versión ${health.version}` : 'Comprobando…'}</p>
      </Card>
      <Card title="Seguridad">
        <ul className="flex flex-col gap-2 text-sm">
          {[
            'Las API Keys y el token de GitHub se cifran con AES-256-GCM; la interfaz solo recibe versiones enmascaradas.',
            'Los archivos del proyecto solo se envían a un proveedor de IA si marcas la autorización en cada propuesta del Coding Agent.',
            'Los cambios del agente requieren aprobación explícita; borrar archivos exige un permiso aparte y siempre hay punto de restauración.',
            'La terminal no usa shell: lista blanca de ejecutables, sin encadenado de comandos y con tiempo máximo.',
            'Eliminar claves, conversaciones o proyectos pide confirmación.',
          ].map((t) => <li key={t} className="flex gap-2"><ShieldCheck className="mt-0.5 size-4 shrink-0 text-accent" aria-hidden />{t}</li>)}
        </ul>
      </Card>
    </Page>
  )
}
