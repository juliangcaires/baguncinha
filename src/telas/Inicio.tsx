import type { Disco } from '../api'
import { tamanho } from '../formato'
import { Icone } from '../Icone'

export function Inicio(props: {
  discos: Disco[]
  /** Scan que continua na memória, para voltar sem ler o disco de novo. */
  escaneado: string | null
  aoVoltar: () => void
  aoEscanear: (caminho: string) => void
  aoEscolherPasta: () => void
}) {
  return (
    <main className="central estado-central">
      <span className="selo" style={{ width: 44, height: 44, color: 'var(--cor-lilas)' }}>
        <Icone nome="buscar" tamanho={25} />
      </span>
      <h1>O que você quer analisar?</h1>
      <p>O scan só lê os tamanhos. Nada é apagado sem você revisar antes.</p>
      <div className="acoes">
        {props.escaneado && (
          <button className="botao contorno" onClick={props.aoVoltar}>
            Voltar para {props.escaneado}
          </button>
        )}
        <button className="botao principal" autoFocus onClick={props.aoEscolherPasta}>
          Escolher uma pasta
        </button>
        {props.discos.map((disco) => (
          <button key={disco.raiz} className="botao" onClick={() => props.aoEscanear(disco.raiz)}>
            {disco.nome} ({disco.raiz.slice(0, 2)}), {tamanho(disco.total - disco.livre, 0)} usados
          </button>
        ))}
      </div>
    </main>
  )
}
