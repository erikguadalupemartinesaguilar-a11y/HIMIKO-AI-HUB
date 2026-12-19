'use client'

import { createContext, useContext, useState, type ReactNode } from 'react'
import { Loader2 } from 'lucide-react'
import { cn } from '@/lib/utils'
import { errMsg } from '@/lib/api'

export const inputCls =
  'w-full rounded-md border border-input bg-background px-3 py-2 text-sm placeholder:text-muted-foreground focus-visible:outline-2 focus-visible:outline-ring disabled:opacity-50'

export function Page({ title, subtitle, children, actions }: { title: string; subtitle?: string; children: ReactNode; actions?: ReactNode }) {
  return (
    <div className="mx-auto flex max-w-5xl flex-col gap-6">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-balance text-2xl font-semibold">{title}</h2>
          {subtitle && <p className="mt-1 text-pretty text-sm text-muted-foreground">{subtitle}</p>}
        </div>
        {actions}
      </div>
      {children}
    </div>
  )
}

export function Card({ title, children, className }: { title?: string; children: ReactNode; className?: string }) {
  return (
    <section className={cn('rounded-lg border border-border bg-card p-4', className)}>
      {title && <h3 className="mb-3 text-sm font-medium text-muted-foreground">{title}</h3>}
      {children}
    </section>
  )
}

export function Btn({ busy, variant = 'primary', className, children, ...p }: React.ButtonHTMLAttributes<HTMLButtonElement> & { busy?: boolean; variant?: 'primary' | 'ghost' | 'danger' }) {
  return (
    <button
      {...p}
      disabled={p.disabled || busy}
      className={cn(
        'inline-flex items-center justify-center gap-2 rounded-md px-3 py-2 text-sm font-medium transition-colors disabled:opacity-50',
        variant === 'primary' && 'bg-primary text-primary-foreground hover:bg-primary/90',
        variant === 'ghost' && 'border border-border bg-secondary text-foreground hover:bg-secondary/70',
        variant === 'danger' && 'border border-destructive/60 text-destructive hover:bg-destructive/10',
        className,
      )}
    >
      {busy && <Loader2 className="size-4 animate-spin" aria-hidden />}
      {children}
    </button>
  )
}

export function Notice({ error, ok }: { error?: string | null; ok?: string | null }) {
  if (!error && !ok) return null
  return (
    <p role={error ? 'alert' : 'status'} className={cn('rounded-md border px-3 py-2 text-sm', error ? 'border-destructive/60 text-destructive' : 'border-accent/50 text-accent')}>
      {error ?? ok}
    </p>
  )
}

export function Empty({ children }: { children: ReactNode }) {
  return <p className="rounded-md border border-dashed border-border p-6 text-center text-sm text-muted-foreground">{children}</p>
}

/** Ejecuta una acción async mostrando carga y error. */
export function useAction() {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [ok, setOk] = useState<string | null>(null)
  async function run<T>(fn: () => Promise<T>, success?: string): Promise<T | undefined> {
    setBusy(true); setError(null); setOk(null)
    try { const r = await fn(); if (success) setOk(success); return r } catch (e) { setError(errMsg(e)); return undefined } finally { setBusy(false) }
  }
  return { busy, error, ok, run, setError }
}

export const ProjectCtx = createContext<{ id: string | null; set: (id: string | null) => void }>({ id: null, set: () => {} })
export const useProject = () => useContext(ProjectCtx)

export function NeedProject() {
  return <Empty>Selecciona o crea un proyecto en la pantalla Projects para usar esta función.</Empty>
}

export type Model = { id: string; provider: string; name: string; is_free: boolean | null; available: boolean | null; favorite: boolean; latency_ms: number | null; capabilities: string[] }
export const modelKey = (m: Pick<Model, 'provider' | 'name'>) => `${m.provider}\u0000${m.name}`

export function ModelSelect({ models, value, onChange, label = 'Modelo' }: { models: Model[]; value: string; onChange: (v: string) => void; label?: string }) {
  return (
    <label className="flex flex-col gap-1 text-xs text-muted-foreground">
      {label}
      <select value={value} onChange={(e) => onChange(e.target.value)} className={inputCls}>
        <option value="">Elegir modelo…</option>
        {models.map((m) => (
          <option key={m.id} value={modelKey(m)}>
            {m.provider} / {m.name}{m.is_free ? ' (gratis)' : ''}{m.available === false ? ' (no disponible)' : ''}
          </option>
        ))}
      </select>
    </label>
  )
}
export const splitKey = (k: string) => { const [provider, model] = k.split('\u0000'); return { provider, model } }
