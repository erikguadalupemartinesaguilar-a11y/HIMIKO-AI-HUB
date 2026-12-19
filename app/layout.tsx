import type { Metadata, Viewport } from 'next'
import './globals.css'

export const metadata: Metadata = {
  title: 'HIMIKO AI HUB',
  description: 'Plataforma multi-IA, estudio de desarrollo y constructor de APK',
}

export const viewport: Viewport = {
  colorScheme: 'dark',
  themeColor: '#15121f',
  width: 'device-width',
  initialScale: 1,
}

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode
}>) {
  return (
    <html lang="es" className="dark bg-background">
      <body className="antialiased font-sans">
        {children}
      </body>
    </html>
  )
}
