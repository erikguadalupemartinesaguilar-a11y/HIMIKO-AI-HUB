/**
 * Voz: reconocimiento (Web Speech API) y síntesis (speechSynthesis).
 * Todo se detecta en tiempo de ejecución: si el WebView del dispositivo no lo ofrece,
 * la interfaz lo dice en español en vez de mostrar un botón que no hace nada.
 */

type RecEvent = { results: ArrayLike<ArrayLike<{ transcript: string }> & { isFinal: boolean }>; resultIndex: number }
type Rec = {
  lang: string; continuous: boolean; interimResults: boolean
  onresult: ((e: RecEvent) => void) | null
  onerror: ((e: { error: string }) => void) | null
  onend: (() => void) | null
  start(): void; stop(): void; abort(): void
}

function recognitionCtor(): (new () => Rec) | null {
  if (typeof window === 'undefined') return null
  const w = window as unknown as { SpeechRecognition?: new () => Rec; webkitSpeechRecognition?: new () => Rec }
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null
}

export const canListen = () => recognitionCtor() !== null
export const canSpeak = () => typeof window !== 'undefined' && 'speechSynthesis' in window && typeof SpeechSynthesisUtterance !== 'undefined'

export const LISTEN_UNSUPPORTED =
  'El reconocimiento de voz no está disponible en este dispositivo o en su WebView. Puedes dictar con el micrófono del teclado de Android.'

const ERRORES: Record<string, string> = {
  'not-allowed': 'No hay permiso para usar el micrófono. Actívalo en Ajustes de Android → Aplicaciones → HIMIKO → Permisos.',
  'service-not-allowed': 'El servicio de reconocimiento de voz está desactivado en este dispositivo.',
  'no-speech': 'No se oyó nada. Inténtalo de nuevo.',
  'audio-capture': 'No se encontró ningún micrófono.',
  network: 'El reconocimiento de voz necesita conexión a internet en este dispositivo.',
  'language-not-supported': 'El idioma español no está disponible para el reconocimiento de voz.',
}
export const listenError = (code: string) => ERRORES[code] ?? `Error de reconocimiento de voz (${code}).`

export type Listener = { stop: () => void }

/** Empieza a escuchar. `onText` recibe el texto parcial; `onFinal` el definitivo. Devuelve null si no hay soporte. */
export function listen(opts: {
  lang?: string
  onText: (t: string) => void
  onFinal: (t: string) => void
  onError: (msg: string) => void
  onEnd: () => void
}): Listener | null {
  const Ctor = recognitionCtor()
  if (!Ctor) { opts.onError(LISTEN_UNSUPPORTED); return null }
  const r = new Ctor()
  r.lang = opts.lang ?? 'es-ES'
  r.continuous = false
  r.interimResults = true
  let finalText = ''
  r.onresult = (e) => {
    let interim = ''
    for (let i = e.resultIndex; i < e.results.length; i++) {
      const res = e.results[i]
      if (res.isFinal) finalText += res[0].transcript
      else interim += res[0].transcript
    }
    opts.onText((finalText + interim).trim())
  }
  r.onerror = (e) => { if (e.error !== 'aborted') opts.onError(listenError(e.error)) }
  r.onend = () => { if (finalText.trim()) opts.onFinal(finalText.trim()); opts.onEnd() }
  try { r.start() } catch { opts.onError('No se pudo iniciar el micrófono.'); return null }
  return { stop: () => { try { r.stop() } catch { /* ya detenido */ } } }
}

export type VoicePrefs = { rate: number; volume: number; voiceURI: string }
export const DEFAULT_VOICE: VoicePrefs = { rate: 1, volume: 1, voiceURI: '' }

export function spanishVoices(): SpeechSynthesisVoice[] {
  if (!canSpeak()) return []
  return window.speechSynthesis.getVoices().filter((v) => v.lang.toLowerCase().startsWith('es'))
}

/** Quita Markdown para que la síntesis no lea símbolos ni bloques de código enteros. */
export function plainForSpeech(md: string): string {
  return md
    .replace(/```[\s\S]*?```/g, ' (bloque de código omitido) ')
    .replace(/`([^`]+)`/g, '$1')
    .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1')
    .replace(/^#{1,6}\s+/gm, '')
    .replace(/[*_~>|]/g, '')
    .replace(/^\s*[-+]\s+/gm, '')
    .replace(/\s+/g, ' ')
    .trim()
}

/** Lee el texto en trozos (los motores cortan los enunciados largos). Devuelve una función para detener. */
export function speak(text: string, prefs: VoicePrefs, onEnd: () => void, onError: (m: string) => void): () => void {
  if (!canSpeak()) { onError('La síntesis de voz no está disponible en este dispositivo.'); return () => {} }
  const synth = window.speechSynthesis
  synth.cancel()
  const chunks = (plainForSpeech(text).match(/[^.!?\n]+[.!?]*\s*/g) ?? []).flatMap((s) => s.match(/.{1,220}(\s|$)/g) ?? [s])
  if (chunks.length === 0) { onEnd(); return () => {} }
  let stopped = false
  const voice = synth.getVoices().find((v) => v.voiceURI === prefs.voiceURI) ?? spanishVoices()[0]
  chunks.forEach((c, i) => {
    const u = new SpeechSynthesisUtterance(c.trim())
    u.lang = voice?.lang ?? 'es-ES'
    if (voice) u.voice = voice
    u.rate = prefs.rate
    u.volume = prefs.volume
    u.onerror = (e) => { if (!stopped && e.error !== 'canceled' && e.error !== 'interrupted') { stopped = true; onError('No se pudo reproducir la voz en este dispositivo.'); onEnd() } }
    if (i === chunks.length - 1) u.onend = () => { if (!stopped) onEnd() }
    synth.speak(u)
  })
  return () => { stopped = true; synth.cancel() }
}
