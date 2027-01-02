import { Link } from 'react-router-dom'
import { Logo } from '../components/Logo'
import { BASE } from '../lib/asset'
import { DOWNLOADS_URL, PROOF_URL, REPO_URL } from '../lib/env'
import './home-footer.css'

export function HomeFooter() {
  return (
    <footer className="hfoot hfoot--scene">
      <div className="hfoot__page">
        <div className="hfoot__brand">
          <Link to="/" className="hfoot__logo" aria-label="Pusaka home"><Logo size={24} /><span>Pusaka</span></Link>
          <p className="hfoot__tag">Wallet recovery and inheritance for Parano1d.</p>
        </div>
        <nav className="hfoot__cols" aria-label="Footer">
          <div className="hfoot__col">
            <p className="hfoot__label">Practice</p>
            <Link to="/recover">Recover a wallet</Link>
            <Link to="/family">Check a family card</Link>
            <Link to="/claim">Rehearse a claim</Link>
          </div>
          <div className="hfoot__col">
            <p className="hfoot__label">Project</p>
            <a href={PROOF_URL}>Mainnet evidence</a>
            <a href={DOWNLOADS_URL}>Downloads</a>
            <a href={REPO_URL} target="_blank" rel="noreferrer">GitHub</a>
          </div>
          <div className="hfoot__col">
            <p className="hfoot__label">Parano1d</p>
            <a href="https://docs.parano1d.org/" target="_blank" rel="noreferrer">Parano1d docs</a>
            <a href="https://docs.parano1d.org/contracts/core" target="_blank" rel="noreferrer">Contract ABI</a>
          </div>
        </nav>
      </div>
      <div className="hfoot__meadow">
        {(['day', 'night'] as const).map((time) => {
          const name = `${BASE}landing/footer-terraces${time === 'night' ? '-night' : ''}`
          return (
            <img key={time} className={`hfoot__img hfoot__img--${time}`} src={`${name}-1600.webp`}
              srcSet={`${name}-1600.webp 1600w, ${name}.webp 2400w`} sizes="100vw" alt="" width={2400} height={800}
              loading="lazy" decoding="async" />
          )
        })}
      </div>
    </footer>
  )
}
