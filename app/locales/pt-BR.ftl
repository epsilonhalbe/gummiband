# Português do Brasil. Veja en.ftl para as chaves e as variáveis.
# Vocabulário: check-in = registro (verbo: marcar), tracker = valor,
# cadência = frequência, nível = Mini/Plus/Elite.

## Navigation

nav-habits = Hábitos
nav-overview = Visão geral

## Core words

cadence-daily = Diário
cadence-weekly = Semanal
cadence-monthly = Mensal
level-mini = Mini
level-plus = Plus
level-elite = Elite
range-30-days = 30 dias
range-90-days = 90 dias
range-all = Tudo

## Dates

# "16 de nov."
date-day-month = { $day } de { $month }
# "seg., 16 de nov."
date-weekday-day = { $weekday }, { $date }
# "Sem. 47"
date-week-short = Sem. { $week }
# "Semana 47, a partir de seg., 16 de nov."
date-week-from = Semana { $week }, a partir de { $date }
# "novembro de 2026"
date-month-year = { $month } de { $year }
# "nov. de 2026"
date-month-year-short = { $month } de { $year }

## Symbols, as a screen reader says them

marker-mini = mini
marker-plus = plus
marker-elite = elite
marker-missed = perdido
marker-pending = pendente
marker-future = futuro
marker-gap = inativo

## Habits screen

habits-empty = Nenhum hábito { $cadence ->
        [daily] diário
        [weekly] semanal
       *[monthly] mensal
    } ainda. Toque em + para criar um.
habits-ended = Hábitos encerrados ({ $count })
habits-create = Criar hábito
habits-reactivate = Reativar
habits-reactivate-label = Reativar { $title }
habits-edit = Editar
habits-edit-label = Editar hábito
status-achieved = Alcançado
status-abandoned = Abandonado

## Streak badge

streak-at-risk = { $count } em risco
streak-label = Sequência { $count }
streak-label-at-risk = Sequência { $count }, em risco
streak-label-broken = Sequência quebrada

## Ending a habit

end-achieved = Alcançado
end-abandon = Desistir
end-achieved-question = Marcar “{ $title }” como alcançado?
end-abandon-question = Desistir de “{ $title }”?
end-consequence = Hoje não aceita mais registros. Você pode reativá-lo depois em Hábitos encerrados.
end-cancel = Cancelar

## Check-in panel

check-in-close = Fechar
check-in-clear = Apagar registro
check-in-less = Menos
check-in-more = Mais
check-in-done = Pronto
check-in-enter-value = Informe { $tracker } para marcar.
check-in-not-a-number = Digite um número, como { $example }.
check-in-target = Meta { $target } { $since }
version-log-value = Registrar { $tracker }
version-tracker-badge = valor
target-hit = meta atingida
target-not-hit = não atingida
target-since = desde { $start }

## Wizard

wizard-new-title = Novo hábito
wizard-edit-title = Editar hábito
wizard-step-basics = Básico
wizard-step-cadence = Frequência
wizard-step-versions = Versões
wizard-title = Título
wizard-why = Por quê: para que serve este hábito?
wizard-what = O quê: o que você vai fazer?
wizard-if-not = Se não: o pior que pode acontecer se você não fizer este hábito
wizard-cadence-fixed = A frequência é escolhida uma vez, ao criar o hábito.
wizard-track-value = Registrar um valor (peso, páginas, …)
wizard-tracker-name = Nome, ex.: Peso
wizard-tracker-unit = Unidade, ex.: kg
wizard-tracker-name-placeholder = <nome do valor>
wizard-unit-locked = A unidade está bloqueada porque há valores registrados. Apague esses registros para mudá-la. O nome continua editável.
wizard-log-value-hint = Registrar o valor conta como mini. Esta versão segue o nome do valor e sai junto com ele.
wizard-version-placeholder = Versão { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }
wizard-add-version = Adicionar versão { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    }
wizard-delete = Excluir
wizard-cancel = Cancelar
wizard-back = Voltar
wizard-next = Próximo
wizard-save = Salvar

## Targets in the wizard

target-set = Definir uma meta
target-set-new = Definir nova meta…
target-at-least = ≥ pelo menos
target-at-most = ≤ no máximo
target-value = Valor da meta
target-current = Meta:
target-undo = Desfazer
target-remove = Remover
target-locked-hint = Esta meta começou em um período anterior e não pode ser removida. Defina uma nova para mudá-la daqui em diante.
target-new-hint = Vale a partir deste período e não altera os anteriores. Substitui a meta atual se ela começou neste período.
target-history = Histórico ({ $count })
target-locked-badge = bloqueada

## Overview

progress-empty = Nenhum hábito ativo ainda.
progress-missed = { $count ->
        [one] { $count } perdido
       *[other] { $count } perdidos
    }
progress-lane = Faixa { $lane }
progress-point = { $title }: { $lane } no dia { $day }
value-chart-target = meta { $target }
value-chart-empty = Nenhum valor neste período.
value-chart-point = { $value } no dia { $day }
value-chart-missed = perdido no dia { $day }
readout-archived-version = { $version } (versão arquivada)
readout-target = meta { $target }
readout-hit = atingida
readout-not-hit = não atingida
export-button = Exportar JSON
export-shared = { $bytes } bytes de JSON compartilhados. Começa assim:
export-saved = A exportação é grande demais para o menu de compartilhar e foi salva como { $name } na pasta Downloads ({ $bytes } bytes). Começa assim:
export-failed = A exportação falhou: { $detail }
export-share-title = Exportação do Gummiband
import-button = Importar JSON
import-done = Hábitos restaurados: { $count }
import-not-empty = A importação só funciona em um app vazio, por isso nada foi alterado. Use em uma instalação nova.
import-refused = Não foi possível importar este arquivo, por isso nada foi alterado. Problemas:
    { $detail }
import-too-large = O arquivo é grande demais para importar ({ $size } KB, limite { $limit } KB). Nada foi alterado.
import-unreadable = Não foi possível ler o arquivo. Nada foi alterado.

## Licenses, in the Overview footer. The license texts stay in English.

licenses-link = Licenças
licenses-own = O Gummiband é software livre: você pode redistribuí-lo e/ou modificá-lo sob os termos da GNU General Public License, versão 3 ou (a seu critério) qualquer versão posterior. Ele vem sem nenhuma garantia. O código-fonte está em { $url }.
licenses-intro = O Gummiband contém este software de terceiros. Abaixo estão os textos de licença originais.
licenses-other = O Gummiband também contém crates Rust de código aberto sob licenças permissivas. Abaixo, cada texto de licença aparece uma vez, seguido dos crates a que se aplica.
licenses-crates = Crates de código aberto

## Refusals from core

error-unknown-habit = Este hábito não existe mais.
error-check-in-future = Não é possível marcar o futuro.
error-check-in-gap = Este hábito não estava ativo nesse período.
error-check-in-ended = Este hábito foi encerrado: reative-o para marcar.
error-check-in-outside-window = Esse período é antigo demais para ser alterado.
error-unknown-version = Essa versão não pertence a este hábito.
error-version-level-mismatch = Essa versão pertence a outro nível.
error-version-archived = Essa versão está arquivada.
error-no-tracker = Este hábito não registra nenhum valor.
error-invalid-value = O valor precisa ser um número.
error-value-required = Informe o valor: registrá-lo é a marcação.
error-value-only-with-log-value = Só a versão que registra o valor guarda um valor.
error-unit-locked = A unidade não pode mudar depois que um valor foi registrado.
error-tracker-has-values = Um valor com registros não pode ser removido.
error-no-target-to-remove = Não há meta para remover.
error-target-locked = Esta meta começou em um período anterior e não pode ser removida; defina uma nova.
error-last-active-version = É preciso ter uma versão { $level }: adicione outra antes de excluir esta.
error-log-value-version-stays = Esta versão registra o valor e fica enquanto o hábito registrar um valor.
error-not-saved = Não foi possível salvar a alteração.
error-database = Erro no banco de dados: { $detail }

## Wizard form errors

form-title-missing = Um hábito precisa de um título.
form-cadence-fixed = A frequência de um hábito existente não pode ser alterada.
form-tracker-name-missing = O valor precisa de um nome.
form-tracker-unit-missing = O valor precisa de uma unidade.
form-target-needs-tracker = Uma meta precisa de um valor registrado.
form-target-needs-number = Uma meta precisa de um número.
form-version-needs-text = Uma versão { $level } precisa de texto.
form-version-missing = Adicione pelo menos uma versão { $level }.
