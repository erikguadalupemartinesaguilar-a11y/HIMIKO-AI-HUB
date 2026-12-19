'use client'

import { useEffect, useRef, useState } from 'react'
import { Copy, Pencil, Plus, RotateCw, Send, Square, Trash2 } from 'lucide-react'
import { api, errMsg, refresh, streamChat, useApi } from '@/lib/api'
import { Btn, inputCls, Model, ModelSelect, Notice, splitKey } from './kit'

type Conv = { id: string; title: string }
type Msg = { id?: string; role: string; content: string; model?: string | null }

export function Chat() {
  const [search, setSearch] = useState('')
  const { data: convs = [] } = useApi<Conv[]>(`/conversations?q=${encodeURIComponent(search)}`)
  const { data: models = [] } = useApi<Model[]>('/models')
  const [cid, setCid] = useState<string | null>(null)
  const [msgs, setMsgs] = useState<Msg[]>([])
  const [target, setTarget] = useState('auto')
  const [mode, setMode] = useState('auto')
  const [allowPaid, setAllowPaid] = useState(false)
  const [input, setInput] = useState('')
  const [streaming, setStreaming] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const abort = useRef<AbortController | null>(null)
  const bottom = useRef<HTMLDivElement>(null)

  useEffect(() => { bottom.current?.scrollIntoView({ block: 'end' }) }, [msgs])

  async function open(id: string) {
    const d = await api(`/conversations/${id}`)
    setCid(id); setMsgs(d.messages); setError(null)
  }

  async function send(regenerate = false) {
    const text = input.trim()
    if (streaming || (!text && !regenerate)) return
    setError(null); setStreaming(true)
    const base = regenerate ? msgs.slice(0, msgs.at(-1)?.role === 'assistant' ? -1 : undefined) : [...msgs, { role: 'user', content: text }]
    setMsgs([...base, { role: 'assistant', content: '' }])
    if (!regenerate) setInput('')
    const ac = new AbortController(); abort.current = ac
    const sel = target === 'auto' ? { provider: 'auto', mode, allow_paid: allowPaid } : splitKey(target)
    let id = cid
    try {
      await streamChat({ conversation_id: cid, message: text, regenerate, ...sel }, (e) => {
        if (e.type === 'meta') { id = e.conversation_id; setCid(id) }
        if (e.type === 'delta') setMsgs((m) => m.map((x, i) => (i === m.length - 1 ? { ...x, content: x.content + e.t } : x)))
        if (e.type === 'model') setMsgs((m) => m.map((x, i) => (i === m.length - 1 ? { ...x, model: `${e.provider}/${e.model}` } : x)))
        if (e.type === 'error') setError(e.message)
      }, ac.signal)
    } catch (e) {
      if ((e as Error).name !== 'AbortError') setError(errMsg(e))
    } finally {
      setStreaming(false); abort.current = null
      if (id) api(`/chat/${id}/cancel`, { method: 'POST', body: {} }).catch(() => {})
      refresh(`/conversations?q=${encodeURIComponent(search)}`); refresh('/stats')
    }
  }

  return (
    <div className="mx-auto grid h-full max-w-6xl gap-4 md:grid-cols-[16rem_1fr]">
      <aside className="flex min-h-0 flex-col gap-2 rounded-lg border border-border bg-card p-3">
        <Btn onClick={() => { setCid(null); setMsgs([]); setError(null) }}><Plus className="size-4" />Nueva conversación</Btn>
        <input aria-label="Buscar conversaciones" placeholder="Buscar…" value={search} onChange={(e) => setSearch(e.target.value)} className={inputCls} />
        <ul className="min-h-0 flex-1 overflow-y-auto">
          {convs.map((c) => (
            <li key={c.id} className={`group flex items-center gap-1 rounded-md px-2 py-1.5 text-sm ${cid === c.id ? 'bg-secondary' : 'hover:bg-secondary/60'}`}>
              <button className="min-w-0 flex-1 truncate text-left" onClick={() => open(c.id)}>{c.title}</button>
              <button aria-label="Renombrar" onClick={async () => { const t = prompt('Nuevo título', c.title); if (t) { await api(`/conversations/${c.id}`, { method: 'PATCH', body: { title: t } }); refresh(`/conversations?q=${encodeURIComponent(search)}`) } }}><Pencil className="size-3.5 text-muted-foreground" /></button>
              <button aria-label="Eliminar" onClick={async () => { if (!confirm('¿Eliminar esta conversación?')) return; await api(`/conversations/${c.id}`, { method: 'DELETE' }); if (cid === c.id) { setCid(null); setMsgs([]) } refresh(`/conversations?q=${encodeURIComponent(search)}`) }}><Trash2 className="size-3.5 text-muted-foreground" /></button>
            </li>
          ))}
        </ul>
      </aside>

      <section className="flex min-h-0 flex-col gap-3">
        <div className="flex flex-wrap items-end gap-3">
          <label className="flex flex-col gap-1 text-xs text-muted-foreground">Modelo
            <select value={target} onChange={(e) => setTarget(e.target.value)} className={inputCls}>
              <option value="auto">AUTO AI (elegir por mí)</option>
              {models.map((m) => <option key={m.id} value={`${m.provider}\u0000${m.name}`}>{m.provider} / {m.name}</option>)}
            </select>
          </label>
          {target === 'auto' && (
            <>
              <label className="flex flex-col gap-1 text-xs text-muted-foreground">Modo
                <select value={mode} onChange={(e) => setMode(e.target.value)} className={inputCls}>
                  <option value="auto">Auto</option><option value="free">Solo gratis</option><option value="fast">Más rápido</option><option value="quality">Mejor calidad</option><option value="coding">Programación</option><option value="reasoning">Razonamiento</option>
                </select>
              </label>
              <label className="flex items-center gap-2 pb-2 text-xs text-muted-foreground"><input type="checkbox" checked={allowPaid} onChange={(e) => setAllowPaid(e.target.checked)} />Permitir modelos de pago</label>
            </>
          )}
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto rounded-lg border border-border bg-card p-4" aria-live="polite">
          {msgs.length === 0 && <p className="text-sm text-muted-foreground">Escribe un mensaje para empezar. El historial se guarda en tu dispositivo.</p>}
          <ul className="flex flex-col gap-4">
            {msgs.map((m, i) => (
              <li key={i} className={m.role === 'user' ? 'self-end max-w-[85%] rounded-lg bg-primary px-3 py-2 text-primary-foreground' : 'max-w-[90%]'}>
                <p className="whitespace-pre-wrap text-pretty text-sm leading-relaxed">{m.content || (streaming && i === msgs.length - 1 ? '…' : '')}</p>
                {m.role !== 'user' && m.content && (
                  <div className="mt-1 flex items-center gap-3 text-xs text-muted-foreground">
                    {m.model && <span>{m.model}</span>}
                    <button className="flex items-center gap-1" onClick={() => navigator.clipboard.writeText(m.content)}><Copy className="size-3" />Copiar</button>
                  </div>
                )}
              </li>
            ))}
          </ul>
          <div ref={bottom} />
        </div>

        <Notice error={error} />
        <form className="flex items-end gap-2" onSubmit={(e) => { e.preventDefault(); send() }}>
          <textarea
            aria-label="Mensaje" rows={2} value={input} placeholder="Escribe tu mensaje…" className={`${inputCls} resize-none`}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing && e.keyCode !== 229) { e.preventDefault(); send() } }}
          />
          {streaming ? (
            <Btn type="button" variant="danger" onClick={() => abort.current?.abort()}><Square className="size-4" />Detener</Btn>
          ) : (
            <>
              <Btn type="button" variant="ghost" aria-label="Regenerar respuesta" disabled={msgs.length === 0} onClick={() => send(true)}><RotateCw className="size-4" /></Btn>
              <Btn type="submit" disabled={!input.trim()}><Send className="size-4" />Enviar</Btn>
            </>
          )}
        </form>
      </section>
    </div>
  )
}
