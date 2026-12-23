import { useState } from 'react'
import { api, type Resultado } from '../api'
import { EspacoLivre, Modal, Tecla } from '../componentes'
import { contar, duracao, tamanho } from '../formato'
import { Icone } from '../Icone'

export function Concluida(props: {
  resultado: Resultado
  aoDesfazer: () => Promise<void>
  aoFechar: () => void
  aoFalhar: (erro: unknown) => void
}) {
  const { resultado } = props
  const [desfazendo, setDesfazendo] = useState(false)
  const nada = resultado.itens === 0
  return (
    <Modal
      titulo="Limpeza concluída"
      largura={560}
      aoFechar={() => !desfazendo && props.aoFechar()}
    >
      <div className="sobre-topo">
        <span className="selo-final" data-falhou={nada}>
          <Icone nome={nada ? 'alerta' : 'ok'} tamanho={32} />
        </span>
        <div>
          <h1>{nada ? 'Nada foi movido' : 'Limpeza concluída'}</h1>
          <p>
            {nada
              ? 'Os itens continuam onde estavam.'
              : `${tamanho(resultado.tamanho)} movidos para a Lixeira em ${duracao(resultado.segundos)}`}
          </p>
        </div>
      </div>
      {!nada && resultado.disco && <EspacoLivre disco={resultado.disco} />}
      {resultado.falhas.length > 0 && (
        <div className="alerta">
          <strong>
            {contar(resultado.falhas.length, 'item ficou', 'itens ficaram')} onde estava
            {resultado.falhas.length > 1 && 'm'}
          </strong>
          <ul>
            {resultado.falhas.slice(0, 50).map((falha) => (
              <li key={falha.caminho}>
                <code>{falha.caminho}</code> {falha.motivo}
              </li>
            ))}
          </ul>
        </div>
      )}
      {!nada && (
        <div className="acoes iguais">
          <button
            className="botao principal alto"
            autoFocus
            disabled={desfazendo}
            onClick={() => {
              setDesfazendo(true)
              void props.aoDesfazer().finally(() => setDesfazendo(false))
            }}
          >
            <Icone nome="desfazer" />
            {desfazendo ? 'Desfazendo…' : 'Desfazer'}
            <Tecla>Ctrl Z</Tecla>
          </button>
          <button
            className="botao alto"
            onClick={() => void api.abrirLixeira().catch(props.aoFalhar)}
          >
            <Icone nome="lixeira" />
            Abrir a Lixeira
          </button>
        </div>
      )}
      <div className="rodape-modal">
        <span>
          {!nada && 'Desfazer funciona com o app aberto e até você esvaziar a Lixeira.'}
        </span>
        <button className="botao-texto" disabled={desfazendo} onClick={props.aoFechar}>
          Fechar
        </button>
      </div>
    </Modal>
  )
}
