# Plano: backup dos saves na nuvem

> Só plano. Nada disto está implementado, e `docs/plano.md` não foi alterado.
> Os pontos que precisam do OK do usuário estão em **"Decisões para aprovar"**
> (no fim) e os conflitos com o plano atual em **"Conflitos com o plano"**.

## 0. O que existe hoje (lido no código)

| Fato | Onde |
| --- | --- |
| O save é **um arquivo por jogo**: `~/dados/saves/<console>/<rom>.srm` (SNES, NES, Genesis, Game Boy); o `.mcr` do PSX não é mais gerado (o PSX saiu na 3.0.0), mas os que já existem seguem na lista branca | `crates/domain/src/saves.rs` (`save_path`) |
| O app lê o arquivo **antes** de ligar o jogo (`load_sram`) e grava quando muda (checa a cada 120 quadros ≈ 2 s) e na saída. Escrita atômica: `<rom>.tmp` + `rename` | `crates/app/src/player.rs` (`run_game`, `flush_save`) |
| O mesmo diretório vai para o core como "save directory" (`set_directories`). Um core pode gravar outros arquivos ali; **não verificado** o que `snes9x`, `fceumm`, `picodrive` e `pcsx_rearmed` deixam além de `.srm`/`.mcr` | `player.rs:256` |
| **Não existe save state.** `.state*` só aparece no `.gitignore`. Decisão do plano: "sem save state" | `docs/plano.md`, tabela de decisões |
| Tamanhos pequenos: SRAM de cartucho ≤ 128 KB; memory card do PSX = 128 KB. Uma coleção grande fica em poucos MB | formato dos cores |
| `~/dados` é a pasta Samba `[retroplay]`: **sem senha, escrita liberada, só rede local**. Quem está na rede lê e grava os saves | `packaging/pi/setup.sh` |
| `retroplay.cfg` fica em `~/retroplay/`, **fora** da rede; chaves desconhecidas são ignoradas | `crates/domain/src/config.rs` |
| Rede: Wi-Fi pelo NetworkManager, tudo via `sudo -n /usr/local/bin/retroplay-net` (sudoers só para ele, `poweroff` e `restart retroplay.service`). O app chama em **thread** e fala por canal (`netctl.rs`, `Job`/`Done`) | `packaging/pi/retroplay-net`, `crates/app/src/netctl.rs` |
| A atualização já faz HTTPS chamando `curl` como processo (`updater.rs`), com `Manifest` e semver em `domain/update.rs` | `updater.rs` |
| Um serviço só: `retroplay.service` (usuário `retroplay`, tty1, `Restart=always`). Sem serviço de rede próprio, só `smbd`/`nmbd`/`avahi`/`ssh` ligados pelo `retroplay-net on` | `packaging/pi/retroplay.service` |
| Entrada só com controle: teclado na tela já existe (`osk.rs`, usado no Wi-Fi) | `domain/src/osk.rs` |
| `retroplay.txt` em `/boot/firmware` é aplicado no 1º boot e apagado (`personalize-img.sh`) | `packaging/pi/img/` |
| **O Pi 3 B+ não tem relógio de hardware.** Depois de ligar, a hora só é certa quando a rede ajusta. Não confiar em `mtime` para decidir qual save é mais novo | hardware; o app só lê o fuso, não a hora certa |
| O jogo roda em laço síncrono na thread principal; ao fechar, o controle volta para `system.rs` (`GameEnd`) | `player.rs`, `system.rs:286-316` |

## 1. O que entra e o que não entra no backup

**Entra** (lista branca, por extensão, dentro de `~/dados/saves/<console>/`):

- `*.srm` (bateria dos cartuchos) e `*.mcr` (memory cards antigos do PSX).
- Se um dia houver save state (hoje o plano proíbe): `*.state`, `*.state[0-9]*`. A
  lista é uma função no domínio, então entra com uma linha.
- Outros arquivos de save que os cores gravarem no mesmo diretório (por exemplo
  `.rtc`) só entram **depois de conferidos no Pi**. Começa só com `.srm` e `.mcr`.

**Não entra, nunca:** ROMs/discos, BIOS (`~/dados/bios`), cores (`~/retroplay/cores`),
`assets/`, o próprio `retroplay.cfg` (opções de cada Pi: rede, tela, tema), o `.tmp` de gravação e
tudo que não for da lista branca. A regra "nunca ROMs, BIOS, cores" fica
garantida por **construção** (lista branca no domínio, com teste), não por
lista de exclusão. O backup também nunca olha fora de `saves/`.

O que sobe para a nuvem é só o conteúdo do arquivo (bytes de SRAM/card) mais o
caminho relativo `console/arquivo`. O nome do jogo aparece no nome do arquivo;
isso é metadado aceitável, mas vale constar no aviso da tela de ativação.

## 2. Destino na nuvem: opções comparadas

Critérios: Pi 3 B+ (1 GB de RAM, 4 núcleos que já estão cheios a 60 fps), Pi OS
Lite 64-bit, conta que o usuário já tem, autenticação sem teclado, poucos MB de
dados, nada de segredo no git.

| Opção | RAM/CPU no Pi | Login só com controle e TV | Dá para versionar/recuperar | Custo | Veredito |
| --- | --- | --- | --- | --- | --- |
| **Google Drive via fluxo de "dispositivo" (device code) + transferência pelo `rclone`** | `rclone` ~30–50 MB, só enquanto sincroniza | **Sim**: o OAuth do Google tem fluxo próprio para TV (código curto + QR, o usuário aprova no celular) | Sim: histórico de versões do Drive | grátis (15 GB) | **Recomendado** |
| `rclone` + Dropbox | igual | Parcial: não há device code oficial; o login usa navegador no mesmo aparelho | Sim | grátis (2 GB) | segunda fase, pela configuração manual |
| `rclone` + S3/Backblaze B2 | igual | **Não** pela TV: são chaves longas para digitar | Sim (versões do bucket) | centavos | opção avançada: o usuário põe o `rclone.conf` pronto |
| WebDAV (Nextcloud etc.) | igual | Não: URL, usuário e senha digitados | depende | depende | avançada, via `rclone.conf` |
| Repositório git privado | `git` + `ssh`/token; histórico cresce | Não: token/chave | Sim, mas binário no git incha e há risco de conflito de merge | grátis | **Não**: binários no git, e o token é segredo de escopo largo |
| API do Drive escrita no app (sem `rclone`) | zero processo extra | Sim | Sim | grátis | o mais enxuto, mas é um cliente HTTP/OAuth nosso para manter; fica como plano B se o `rclone` pesar |
| Cópia pela rede local (rsync para um NAS/Mac) | mínimo | Sim (nada para logar) | só se o destino fizer | grátis | **não é nuvem**; vale como destino extra, já que `retroplay.local` e SSH existem. Fora do escopo |

**Recomendação:** **Google Drive, escopo `drive.file`** (o app só enxerga os arquivos
que ele mesmo criou, nada do resto do Drive do usuário), **autenticado pelo fluxo de
dispositivo implementado no app (via `curl`, como o `updater.rs`)** e **transferência
pelo `rclone`** como um processo auxiliar, de curta duração, sob `nice`.
Motivos:

1. O login pela TV é o requisito mais difícil; o fluxo de dispositivo do Google
   resolve exatamente isso (o usuário abre `google.com/device` no celular e digita
   o código, ou lê o QR).
2. O `rclone` já resolve HTTP, renovação de token (refresh), repetição com espera e
   `--backup-dir` (histórico) para vários destinos. Trocar de destino depois é
   mexer no `rclone.conf`, não no app.
3. O app já usa processos externos (`curl`, `sudo`, `nmcli`) por thread. Nada novo
   no padrão de arquitetura. Só roda quando preciso, nunca durante o jogo.
4. Um `rclone` de uso pontual (`copyto`/`lsjson`, `--transfers 1`,
   `GOMAXPROCS=1`) usa pouca RAM e termina; o Pi tem folga fora do jogo.

Pontos a **confirmar antes de codar** (não confirmei, estou lembrando da
documentação do Google): (a) o fluxo de dispositivo permite o escopo `drive.file`;
(b) o app OAuth precisa estar publicado "em produção" (escopo não sensível,
sem revisão), senão o refresh token expira em 7 dias no modo de teste; (c) quem cria o
projeto no Google Cloud é o dono do projeto (o usuário), e o `client_id` entra na
configuração do sistema, não no git (ver seção 5).

Instalação do `rclone`: baixar o binário arm64 **fixado por versão e SHA-256** no
`setup.sh` (como já se faz com o Zaparoo Core 2.24.0), não o do `apt` (o do Bookworm é
antigo). Cerca de 20 MB no cartão.

## 3. Quando sincronizar, conflito e falta de rede

### Regras gerais

- **O jogo e o save local sempre vêm primeiro.** O backup nunca atrasa, bloqueia ou
  derruba o jogo, e nunca liga o Wi-Fi sozinho (respeita a opção "Rede" do plano).
- **Nada de rede enquanto o jogo roda** (processo a mais disputa os 4 núcleos e
  pode causar soluço a 60 fps). Os saves seguem protegidos no disco local; só a
  cópia da nuvem pode ficar defasada se a energia cair em pleno jogo.
- A sincronização é uma **thread** com processos `rclone` por baixo, padrão `netctl.rs`:
  tarefa → `Done` pelo canal, com limite de tempo.

### Quando

| Momento | O que faz | Bloqueia? |
| --- | --- | --- |
| **Ao ligar o jogo** (antes do `load_sram`) | consulta a nuvem **só deste jogo**; se a nuvem tem versão mais nova (ver abaixo), baixa; espera até ~5 s e, sem resposta, joga com o local | até 5 s com a tela "Conferindo save na nuvem…"; só se a nuvem estiver ligada e a rede ativa |
| **Ao sair do jogo** (`GameEnd`, qualquer motivo) | envia o save deste jogo em segundo plano | não: a lista aparece na hora |
| **Ao ligar o console, com rede** | reconcilia **todos** os saves (sobe os pendentes, baixa os que só existem na nuvem) | não: em segundo plano; os conflitos entram numa fila de perguntas |
| **Quando a rede volta** (Wi-Fi conecta, `Rede` ligada) | repete a reconciliação | não |
| **Manual**: Configurações → Backup → "Sincronizar agora" | reconcilia tudo e mostra o resultado | mostra progresso |
| **Antes de Desligar** (opção do menu) | se houver pendência e rede, envia (limite de ~10 s) e desliga | pouco |
| Periódico durante o jogo | **não** | |

### Como decide (a regra, sem usar relógio)

O estado local guarda, por arquivo, o **hash do último estado sincronizado**
(`base`) em `~/retroplay/nuvem/estado.json`. A cada reconciliação, para cada
arquivo, comparam-se `local`, `nuvem` e `base` (3 vias):

| local vs base | nuvem vs base | Ação |
| --- | --- | --- |
| igual | igual | nada |
| mudou | igual | **envia** |
| igual | mudou | **baixa** (só se o jogo não está rodando) |
| mudou | mudou (e `local ≠ nuvem`) | **conflito** |
| só local existe | não existe | envia |
| não existe | só nuvem existe | baixa (restauração) |
| sem `base` (primeira vez neste cartão), os dois existem e diferem | | **conflito** |

Isso não depende de `mtime`, que não é confiável no Pi (sem relógio de hardware).
O hash vem do próprio `rclone` (`lsjson --hash`, MD5 no Drive); o domínio trata o
valor como texto opaco e compara.

### Conflito (dois aparelhos jogaram sem sincronizar)

Save é binário: não há como mesclar. Regra: **nunca apagar nenhum dos dois**.

1. Os dois ficam guardados: o da nuvem é copiado para
   `SixteeN-Pi/conflitos/<console>/<arquivo>.<data>.srm` (também sem confiar em
   relógio: usa um contador/ID do aparelho se a hora estiver errada).
2. O console mostra uma tela com A/B no controle: **"Este videogame"** ×
   **"Nuvem"**, com data de modificação (quando a hora for confiável), tamanho e
   o nome do jogo. B adia (o jogo usa o local, a pergunta volta no próximo boot).
3. A escolhida vira a ativa nos dois lados; a outra continua em `conflitos/`.
4. Se for pedido durante o "ao ligar o jogo": a pergunta vem **antes** de ligar o
   core (o jogo não pode ter o save trocado depois do `load_sram`).

**Histórico de versões:** ao sobrescrever um arquivo na nuvem, o `rclone` move o
anterior para `SixteeN-Pi/historico/<AAAA-MM-DD>/…` (`--backup-dir`), com
limpeza das mais antigas (ex.: 30 dias ou 10 por jogo). Protege contra o caso do
save bom sobrescrito por um save vazio (por exemplo, cartão novo jogando de novo).

**Proteção específica:** nunca enviar um arquivo **vazio**, nem um que seja
só zeros/0xFF, por cima de um save maior na nuvem sem confirmação (o `flush_save`
já ignora SRAM vazia).

### Falta de rede

Não há fila separada: a "fila" é implícita (arquivo cujo hash ≠ `base`). Sem rede,
o app joga e grava só local. Na próxima ocasião (ligar com rede, rede voltou, sair
do jogo com rede, manual) o pendente sobe. Falhas de rede: tenta de novo na próxima
ocasião, com espera crescente (1, 5, 30 min) entre tentativas **automáticas** (a
manual ignora a espera), sem repetir em laço. O erro aparece uma vez, discreto
("Backup na nuvem: sem conexão, tento depois"), e não interrompe nada. Token
expirado/revogado: estado "precisa entrar de novo" nas Configurações (sem pop-up no jogo).

## 4. Configurar e autenticar só com o controle

Nova entrada em **Configurações → Backup na nuvem** (`Opt::Backup`), seguindo o padrão
de `Opt::Update`/Wi-Fi.

1. **Pré-requisitos mostrados na tela:** "Rede ligada e Wi-Fi conectado." Se não, a
   linha leva ao Wi-Fi já existente.
2. **Entrar com o Google:** o app pede ao Google um código de dispositivo (`curl`,
   escopo `drive.file`) e mostra na TV: **o código curto** (ex.: `ABCD-EFGH`), o
   endereço `google.com/device` e um **QR** que leva direto ao endereço com o código.
   O usuário lê o QR com o celular (ou digita o código), faz login e aprova.
   Enquanto isso, o app consulta o resultado no intervalo que o Google indicar
   ("Aguardando você aprovar no celular…"; B cancela; expira no tempo do código).
   QR: a geração é código puro e pequeno (precisa de um crate ou de ~300 linhas
   próprias; a decidir na etapa 5).
3. **Pronto:** a tela mostra a conta (e-mail) e oferece "Sincronizar agora", ligar/
   desligar e "Sair da conta" (apaga as credenciais locais; **não** apaga a nuvem).
4. **Opção de nome do aparelho** (ex.: "Sala"), digitado no teclado na tela que já
   existe; serve para a tela de conflito e para o histórico.
5. **Plano B de login** quando o celular não é opção: um `nuvem.txt` ao lado do
   `retroplay.txt` em `/boot/firmware` (o mecanismo do firstboot que já existe), ou
   SSH, para colar um `rclone.conf` pronto (S3/B2/WebDAV/outra conta). Sem digitar
   token longo na TV.

### Onde ficam as credenciais (e como não vão para o git)

- `~/retroplay/nuvem/rclone.conf`, modo `600`, dono `retroplay`. O `rclone` **reescreve**
  esse arquivo ao renovar o token, então precisa ser gravável pelo usuário do
  serviço.
- **Nunca** em `~/dados` (é a pasta Samba aberta sem senha na rede local), nunca no
  `retroplay.cfg` (que é regravado por inteiro pelo app e que pode ser lido
  por qualquer coisa que o abra), nunca em argumento de linha de comando (o `ps`
  mostra), nunca em log. Chaves/segredos passam por arquivo ou entrada padrão, como o
  `retroplay-net` faz com senhas.
- O `client_id`/`client_secret` do app do Google **não** vão para o repositório
  (mesmo privado). Ficam em `~/retroplay/nuvem/oauth.json` (`600`), colocado pelo
  `personalize-img.sh`/`setup.sh` a partir de arquivo local fora do repo ou variável de
  ambiente na hora de montar a `.img`. (O "secret" do fluxo de dispositivo não é
  confidencial como em um servidor, mas segue a regra do projeto.)
- Adicionar ao `.gitignore`: `/nuvem/`, `rclone.conf`, `oauth.json`, `nuvem.txt`.
- O backup do próprio token nunca entra no backup dos saves (fora da lista branca).
- Ao "Sair da conta": revogar no Google (`curl` ao endpoint de revogação) quando
  houver rede, e apagar `rclone.conf`/`estado.json` sempre.

## 5. Restaurar em um cartão novo

Pelo mesmo menu, nada especial além do fluxo de login:

1. Grava a `.img`, liga, conecta o Wi-Fi (já é fluxo da TV), copia ou não as ROMs.
2. Configurações → Backup → "Entrar com o Google" (mesma conta).
3. Como o estado local está vazio (sem `base`), o app vê arquivos só na nuvem e
   pergunta uma vez: **"Encontrei N saves de 6 jogos. Restaurar neste videogame?"**
   (A = sim). Restaura tudo, sem sobrescrever nada que já exista; se existir um
   arquivo local diferente do da nuvem, é **conflito** (seção 3), não sobrescrita.
4. Se algum dos jogos ainda não está no cartão novo (sem ROM), o save é restaurado
   mesmo assim e fica esperando a ROM. Não há ligação entre save e ROM além do nome.
5. O ID do aparelho é criado na **primeira ligação com a nuvem**, não no build da
   `.img` (a mesma imagem é gravada em vários cartões, então o ID não pode vir
   assada nela).
6. Se o nome da ROM mudou, o save não casa. Mostrar um aviso na restauração ("save
   sem jogo correspondente") em vez de apagar.

## 6. Etapas, divisão entre `domain` e `app`, versão e riscos

### O que fica em `crates/domain` (testável no Mac, sem SDL/libretro/rede)

Novo módulo `backup.rs` (sem processo, sem relógio, sem rede), com testes:

- `is_backup_file(path)` e `backup_key(save_dir, path)`: lista branca e caminho
  relativo `console/arquivo`; teste: ROM, BIOS, `.so`, `.tmp`, `retroplay.cfg`,
  `rclone.conf` nunca entram.
- `State` / `Entry` (hash base por arquivo) com `parse`/`to_json` (usa `serde_json`,
  que o domínio já tem).
- `plan(local, remote, base) -> Vec<Step>` (`Upload`, `Download`, `Conflict`,
  `Skip`): a tabela 3-vias da seção 3, incluindo "sem base", "só local", "só nuvem",
  "vazio nunca sobrescreve". É o miolo, onde mais se erra, e testa-se tudo no Mac.
- `parse_lsjson` para a saída do `rclone lsjson --hash`.
- `DeviceFlow`: parser da resposta do código de dispositivo (código, URL, intervalo,
  validade) e máquina de estados da espera (`pending`/`slow_down`/`denied`/`expired`/
  `token`), sem HTTP.
- Backoff (1, 5, 30 min) como função pura.
- `Config`: chaves `cloud_backup = on|off` e `device_name`, com valores padrão (chave
  ausente = desligado), no mesmo padrão de `update_url` (já ignorando desconhecidas).

### O que fica em `crates/app`

- `cloud.rs` (padrão `netctl.rs`): thread que roda `rclone` (`lsjson`, `copyto`,
  `moveto`, `--backup-dir`) com `nice`, `GOMAXPROCS=1`, timeout, e devolve `Done`.
  `curl` para o fluxo de dispositivo. Dependência no `rclone` só por nome de binário
  (como `curl`/`sudo`): sem dependência por path, sem crate novo para rede.
- Ganchos no `player.rs`/`system.rs`: antes do `load_sram` (esperar o pull de um jogo,
  até 5 s), em `GameEnd` (disparar o push) e em "Desligar".
- `menu.rs`: `Opt::Backup`, tela de login (código + QR), tela de conflito A/B, tela
  de restauração, linha de status. Testes de menu automáticos, no padrão de
  `menu.rs`/`shot`.
- Capturas de tela (`retroplay shot`) das telas novas para conferir no Mac.

### Em `packaging`/`scripts`

- `setup.sh`: instalar o `rclone` arm64 fixado por versão + SHA-256; criar
  `~/retroplay/nuvem` com `700`; copiar `oauth.json` se existir.
- `.gitignore`, `personalize-img.sh` (opcional: `nuvem.txt`).
- **Sem mudança no sudoers e sem serviço novo**: tudo roda como o usuário
  `retroplay` dentro do app. Nada de `retroplay-net`.

### Etapas pequenas (cada uma entregável e testável sozinha)

1. **Domínio: lista branca + `plan` 3-vias + `lsjson` + estado** (`backup.rs`), só testes.
   Entrega a parte de decisão, a mais crítica.
2. **Domínio: fluxo de dispositivo e backoff**, só testes.
3. **App: `cloud.rs` com um destino de pasta local** (sem Google): o `rclone` aponta
   para uma pasta (`type = alias`/`local`). Prova o `plan` + `rclone` + ganchos
   (sair do jogo, ligar o jogo) no Mac sem conta nenhuma. Opção oculta, só no
   `retroplay.cfg`.
4. **App: tela de Backup (status, ligar/desligar, sincronizar agora) e tela de
   conflito**, com capturas.
5. **App: login pelo Google** (código + QR) e armazenamento do token. Precisa do
   projeto OAuth criado pelo usuário e de teste real.
6. **Restauração em cartão novo + "Sair da conta" + histórico/limpeza**.
7. **Pi: `setup.sh` com `rclone`, medir RAM/CPU/jogo a 60 fps com sync em segundo
   plano, medir o tempo do pull "ao ligar o jogo"**, testes com Wi-Fi caindo no meio.

Cada etapa pode virar PATCH interno sem release; **uma única versão MINOR sai no fim.**

### Versão e CHANGELOG

- **MINOR: 1.1.0** (coisa nova, nada quebra): um `## [1.1.0]` no `CHANGELOG.md`
  descrevendo o backup na nuvem; `version` no `[workspace.package]`; tag `v1.1.0`;
  gerar com `scripts/release.sh`, que exige a seção no CHANGELOG.
- Não é MAJOR: o layout de `~/dados` e o formato do `retroplay.cfg` não mudam (chaves novas
  são opcionais e a ausência = desligado). Quem atualiza de 1.0.x pela rede recebe só o
  binário; **o `rclone` só chega por `setup.sh`/`.img`**, então a atualização pela
  rede do binário sozinho **não instala o `rclone`**: a tela de Backup deve avisar
  "rclone não instalado" em vez de falhar. (Se isso for ruim, a atualização pelo
  pacote precisaria carregar também o `rclone`; hoje o pacote só leva o `retroplay`.)

### Riscos

| Risco | Mitigação |
| --- | --- |
| Sync derruba o fps | só fora do jogo; `nice`; 1 transferência por vez; medir no Pi (etapa 7) |
| Pull "ao ligar o jogo" atrasa a partida | teto de 5 s e jogar local; só nesse jogo |
| Save trocado debaixo do jogo | baixar só antes do `load_sram`; nunca enquanto o jogo roda (o `flush_save` sobrescreveria) |
| Sobrescrever save bom por um vazio/novo | 3 vias, vazio nunca vence, histórico com `--backup-dir`, conflito guarda os dois |
| Relógio errado no Pi | nenhuma decisão usa `mtime`/hora; só hash e `base` |
| Token vaza | `600`, fora do `~/dados`/cfg/log/git; revogar ao sair da conta |
| Token expira (app Google em "teste": 7 dias) | publicar o app OAuth em produção (escopo não sensível); estado "entrar de novo" claro |
| Cores gravam outros arquivos em `saves/` | lista branca só `.srm`/`.mcr`; conferir no Pi o que mais aparece |
| `rclone` não instalado após atualização pela rede | detectar e avisar (acima) |
| QR e login no celular com a TV a 1280×720 | código grande na tela também; QR é conforto, não obrigação |
| Dois controles de escrita em `saves/` (jogo e Samba) | já é assim hoje; o backup só lê arquivos fechados (não pega `.tmp`) |
| Nome do jogo no nome do arquivo na nuvem | avisar na tela de ativação |

## Conflitos com o plano atual (`docs/plano.md`)

Nenhum bloqueia, mas precisam de decisão consciente:

1. **"Um binário Rust"** (decisão de App): o `rclone` é um **segundo binário** no
   sistema (como o Zaparoo Core e o `curl`). Não é cargo nem biblioteca, mas é novo.
   Alternativa: cliente do Drive escrito no app (etapa mais longa, sem `rclone`).
2. **"Saves como no console, sem save state"**: o backup respeita; `.state*` ficam
   fora. O pedido original citava save states, mas **nada os grava hoje**.
3. **"Rede desligada continua desligada"** (Rede): o backup não liga o Wi-Fi.
   Com a rede desligada, o backup espera.
4. **Pasta Samba aberta na rede**: o save fica gravável por qualquer um da rede local
   (a decisão atual é essa). O backup replicará o que estiver lá, e as credenciais
   ficam fora dessa pasta por isso.
5. **"Atualização pela rede troca só o binário"**: não leva o `rclone` (ver
   Versão acima).
6. **Plano diz "sem repositório público"** para as atualizações; o backup não depende
   disso.

## Decisões para aprovar

1. **Destino:** Google Drive (escopo `drive.file`) como único destino da v1, com
   `rclone.conf` manual para os outros? *(recomendado)*
2. **Mecanismo:** `rclone` (processo auxiliar, fixado por versão e SHA no `setup.sh`)
   ou cliente próprio do Drive dentro do app (sem 2º binário, mais código)?
3. **Login:** fluxo de dispositivo do Google com código + QR na TV. Isso exige que **o
   usuário crie o projeto OAuth** no Google Cloud (e o publique). Aceita?
4. **Quando:** pull ao ligar o jogo (teto de 5 s), push ao sair, reconciliação ao
   ligar com rede e manual; nunca durante o jogo, nunca ligando a rede sozinho?
5. **Conflito:** perguntar na TV (este aparelho × nuvem), guardando sempre os dois e
   um histórico de versões na nuvem, sem usar hora para decidir?
6. **Escopo do backup:** só `.srm` e `.mcr` (sem save state, coerente com o plano)?
7. **Versão:** sai como **1.1.0** (MINOR), com o `rclone` chegando só pela `.img`/
   `setup.sh` (a atualização do binário não o instala)?
8. **Credenciais:** `~/retroplay/nuvem/` (`700`/`600`), `client_id` fora do git. OK?

Pontos que eu **não consegui confirmar** só lendo o repositório: se o `drive.file`
funciona no fluxo de dispositivo e a regra de expiração do token em app de teste (vem
da documentação do Google, de memória); o que cada core grava na pasta de saves além de
`.srm`/`.mcr`; e o custo real do `rclone` no Pi 3 B+ durante o jogo.
