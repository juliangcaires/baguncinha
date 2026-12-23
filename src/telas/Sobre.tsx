import { useState } from 'react'
import { Logo } from '../BarraTitulo'
import { Modal } from '../componentes'
import { aplicarTema, lerTema, type Tema } from '../tema'

const TEMAS: [Tema, string][] = [
  ['escuro', 'Escuro'],
  ['claro', 'Claro'],
  ['sistema', 'Igual ao Windows'],
]

export function Sobre({ aoFechar }: { aoFechar: () => void }) {
  const [tema, setTema] = useState(lerTema)
  return (
    <Modal titulo="Sobre o Baguncinha" largura={440} aoFechar={aoFechar}>
      <div className="sobre-topo">
        <Logo tamanho={40} />
        <div>
          <h1>Baguncinha</h1>
          <p>Versão {__VERSAO__}, licença MIT</p>
        </div>
      </div>
      <p>Mostra onde o espaço do disco está. O que você limpa vai para a Lixeira do Windows.</p>
      <fieldset className="temas">
        <legend>Tema</legend>
        {TEMAS.map(([valor, rotulo]) => (
          <label key={valor}>
            <input
              type="radio"
              name="tema"
              checked={tema === valor}
              onChange={() => {
                aplicarTema(valor)
                setTema(valor)
              }}
            />
            {rotulo}
          </label>
        ))}
      </fieldset>
      <div className="acoes fim">
        <button className="botao alto" onClick={aoFechar}>
          Fechar
        </button>
      </div>
    </Modal>
  )
}
