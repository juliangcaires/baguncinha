import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef, useState } from 'react'
import {
  api,
  type Resultado,
  type Revisao as DadosDaRevisao,
  type Total,
} from '../api'
import { Barra, EspacoLivre, Modal, Nome, Tecla } from '../componentes'
import { contar, numero, tamanho } from '../formato'
import { Icone, Selo } from '../Icone'

export function Revisao(props: {
  temScan: boolean
  aoMarcar: (total: Total) => void
  aoFechar: () => void
  aoVerSugestoes: () => void
  aoLimpar: (resultado: Resultado) => void
}) {
  const [dados, setDados] = useState<DadosDaRevisao | null>(null)
  const [erro, setErro] = useState<string | null>(null)
  const [noGit, setNoGit] = useState<Set<number> | null>(null)
  const [gitFalhou, setGitFalhou] = useState(false)
  const [andamento, setAndamento] = useState<{ feitos: number; total: number } | null>(null)
  const limpando = useRef(false)

  useEffect(() => {
    if (!props.temScan) return
    api.revisar().then(setDados, (motivo) => setErro(String(motivo)))
    api.versionados().then(
      ({ itens, falhou }) => {
        setNoGit(new Set(itens))
        setGitFalhou(falhou)
      },
      () => {
        setNoGit(new Set())
        setGitFalhou(true)
      },
    )
    const ouvinte = listen<{ feitos: number; total: number }>('limpeza', ({ payload }) => {
      if (limpando.current) setAndamento(payload)
    })
    return () => void ouvinte.then((parar) => parar())
  }, [props.temScan])

  const total = dados?.total
  // Espera a conferência do Git: o aviso não pode chegar depois da confirmação.
  const podeLimpar =
    !!total && total.itens > 0 && !dados.impedimentos.length && !andamento && noGit !== null

  const tirar = async (ids: number[]) => {
    try {
      props.aoMarcar(await api.marcar(ids, false))
      setDados(await api.revisar())
      setNoGit((antes) => new Set([...(antes ?? [])].filter((id) => !ids.includes(id))))
    } catch (motivo) {
      setErro(String(motivo))
    }
  }

  const limpar = async () => {
    if (!podeLimpar || limpando.current) return
    limpando.current = true
    setErro(null)
    setAndamento({ feitos: 0, total: total.itens })
    try {
      props.aoLimpar(await api.limpar(total))
    } catch (motivo) {
      setErro(String(motivo))
      setAndamento(null)
      limpando.current = false
    }
  }

  const fechar = () => {
    if (!limpando.current) props.aoFechar()
  }

  if (!props.temScan || total?.itens === 0)
    return (
      <Modal titulo="Revisão de limpeza" largura={560} aoFechar={fechar}>
        <h1>Nada na limpeza ainda</h1>
        <p>Marque itens no Explorador ou comece pelo que dá para recriar.</p>
        <div className="acoes fim">
          <button className="botao contorno alto" onClick={fechar}>
            Fechar
          </button>
          {props.temScan && (
            <button className="botao principal alto" autoFocus onClick={props.aoVerSugestoes}>
              Ver o que dá para limpar
            </button>
          )}
        </div>
      </Modal>
    )

  return (
    <Modal titulo="Revisão de limpeza" largura={760} aoFechar={fechar}>
      <div
        className="revisao"
        onKeyDown={(evento) => {
          if (evento.ctrlKey && evento.key === 'Enter' && !evento.repeat) void limpar()
        }}
      >
        <div className="revisao-topo">
          <div>
            <h1>
              {total
                ? `Mover ${contar(total.itens, 'item', 'itens')} para a Lixeira?`
                : 'Conferindo a seleção…'}
            </h1>
            <p>
              Nada é apagado de vez. Você pode desfazer aqui ou restaurar pela Lixeira do Windows.
            </p>
          </div>
          {total && (
            <div className="revisao-total">
              <strong>{tamanho(total.tamanho)}</strong>
              <span>{contar(total.arquivos, 'arquivo', 'arquivos')}</span>
            </div>
          )}
        </div>

        {dados && total && (
          <>
            <ul className="revisao-lista" tabIndex={0} aria-label="Itens da limpeza">
              {dados.itens.map((item) => (
                <li key={item.id} data-quente={item.naoCabe}>
                  <Selo item={item} />
                  <div className="revisao-nome">
                    <Nome>{item.nome}</Nome>
                    <code title={item.pasta}>{item.pasta}</code>
                  </div>
                  <span className="revisao-motivo" data-quente={item.naoCabe || !!noGit?.has(item.id)}>
                    {item.naoCabe
                      ? 'Maior que a Lixeira'
                      : noGit?.has(item.id)
                        ? 'Tem arquivos no Git'
                        : item.motivo}
                  </span>
                  <span className="revisao-tamanho">{tamanho(item.tamanho)}</span>
                  <button
                    className="botao-icone"
                    aria-label={`Tirar ${item.nome} da limpeza`}
                    disabled={!!andamento}
                    onClick={() => void tirar([item.id])}
                  >
                    <Icone nome="fechar" />
                  </button>
                </li>
              ))}
              {total.itens > dados.itens.length && (
                <li className="revisao-resto">
                  e mais {numero(total.itens - dados.itens.length)} itens menores
                </li>
              )}
            </ul>
            {dados.disco && <EspacoLivre disco={dados.disco} aMover={total.tamanho} />}
            {[...dados.impedimentos, ...dados.avisos].map((texto) => (
              <div key={texto} className="alerta linha-alerta">
                <Icone nome="alerta" />
                <span>{texto}</span>
              </div>
            ))}
            {gitFalhou && (
              <div className="alerta linha-alerta">
                <Icone nome="alerta" />
                <span>
                  Não deu para conferir no Git todos os projetos. Pode haver arquivos versionados
                  entre os itens.
                </span>
              </div>
            )}
            {!!noGit?.size && (
              <div className="alerta linha-alerta">
                <Icone nome="alerta" />
                <span>
                  {contar(noGit.size, 'item tem', 'itens têm')} arquivos salvos no Git. Apagar vai
                  aparecer como mudança no projeto.
                </span>
                <button
                  className="botao medio"
                  disabled={!!andamento}
                  onClick={() => void tirar([...noGit])}
                >
                  Tirar da limpeza
                </button>
              </div>
            )}
            {dados.disco && !dados.impedimentos.length && (
              <div className="revisao-cabe">
                <Icone nome="ok" />
                Cabe na Lixeira: {tamanho(dados.disco.lixeiraUsada)} em uso de um limite de{' '}
                {tamanho(dados.disco.lixeiraLimite, 0)} neste disco.
              </div>
            )}
          </>
        )}
        {erro && (
          <div className="alerta linha-alerta" role="alert">
            <Icone nome="alerta" />
            <span>{erro}</span>
          </div>
        )}
        <div className="acoes fim">
          {andamento ? (
            <div className="revisao-andamento" role="status">
              <span>
                Movendo para a Lixeira: {numero(andamento.feitos)} de {numero(andamento.total)}
              </span>
              <Barra parte={andamento.feitos / andamento.total} altura={8} />
            </div>
          ) : (
            <>
              <button className="botao contorno alto" autoFocus onClick={fechar}>
                Cancelar<Tecla>Esc</Tecla>
              </button>
              <button
                className="botao principal alto"
                disabled={!podeLimpar}
                onClick={() => void limpar()}
              >
                {total && noGit === null ? 'Conferindo o Git…' : 'Mover para a Lixeira'}
                <Tecla>Ctrl Enter</Tecla>
              </button>
            </>
          )}
        </div>
      </div>
    </Modal>
  )
}
