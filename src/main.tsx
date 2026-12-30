import { StrictMode, useRef } from 'react'
import { createRoot } from 'react-dom/client'
import '@fontsource-variable/fraunces'
import '@fontsource-variable/geist'
import './style.css'
import { version } from '../package.json'

function App() {
  const about = useRef<HTMLDialogElement>(null)

  return (
    <main>
      <header>
        <img width="32" height="32" src="/flower.svg" alt="" />
        <strong>Pusaka</strong>
        <button type="button" onClick={() => about.current?.showModal()}>
          About this build
        </button>
      </header>
      <section aria-labelledby="title">
        <p className="label">Parano1d · Family wallet</p>
        <h1 id="title">Wallet recovery<br />and inheritance.</h1>
        <p className="intro">A place to practice recovering your wallet and passing NOID to your family.</p>
      </section>
      <footer>Development build · No wallet connected</footer>
      <dialog ref={about} aria-labelledby="about-title">
        <p className="label">Version {version}</p>
        <h2 id="about-title">About Pusaka</h2>
        <p>This build only displays the local interface. It cannot import keys, connect to a node or move funds.</p>
        <form method="dialog"><button>Close</button></form>
      </dialog>
    </main>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode><App /></StrictMode>,
)
