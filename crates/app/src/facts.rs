//! Curiosidades da tela de boot: (console ou jogo, texto). Cada texto cabe em
//! até 3 linhas na tela (o teste `facts_fit` confere o tamanho).

use retroplay_domain::Console;

/// Uma curiosidade do console, escolhida por `n` (qualquer número).
#[cfg(test)]
pub fn for_console(console: Console, n: usize) -> (&'static str, &'static str) {
    let count = FACTS.iter().filter(|f| f.0 == console).count();
    FACTS
        .iter()
        .filter(|f| f.0 == console)
        .nth(n % count.max(1))
        .map_or(("", ""), |f| (f.1, f.2))
}

/// (console, jogo ou console, texto).
pub const FACTS: &[(Console, &str, &str)] = &[
    // NES
    (Console::Nes, "NES", "O Famicom saiu no Japão em 1983. O NES só chegou aos Estados Unidos em 1985, redesenhado para parecer um aparelho de vídeo."),
    (Console::Nes, "NES", "O NES tinha um chip de travamento, o 10NES, que impedia cartuchos sem licença de rodar no console."),
    (Console::Nes, "NES", "The Legend of Zelda foi o primeiro cartucho de NES com bateria interna para guardar o seu progresso."),
    (Console::Nes, "NES", "O NES vendeu cerca de 62 milhões de unidades no mundo todo."),
    (Console::Nes, "NES", "O R.O.B., um robozinho de brinquedo, ajudou a vender o NES nos Estados Unidos como brinquedo, e não como videogame."),
    (Console::Nes, "NES", "O direcional em cruz foi criado por Gunpei Yokoi para os Game & Watch e virou padrão em quase todo controle."),
    (Console::Nes, "NES", "A Zapper, a pistola de luz do NES, é a arma de Duck Hunt."),
    (Console::Nes, "NES", "O processador do NES é um Ricoh 2A03, parente do 6502, a menos de 1,8 MHz."),
    (Console::Nes, "NES", "O NES mostra no máximo 8 sprites por linha. Quando passa disso, os personagens piscam: é o famoso flicker."),
    (Console::Nes, "NES", "Os cartuchos de NES podiam trazer chips extras, os mappers, que ampliavam a memória e os gráficos do console."),
    (Console::Nes, "NES", "Kirby's Adventure, de 1993, foi um dos últimos grandes jogos do NES e usava um chip extra, o MMC3, no cartucho."),
    (Console::Nes, "NES", "Metroid e Castlevania estrearam em 1986 no Famicom Disk System, um acessório que só existiu no Japão."),
    (Console::Nes, "NES", "Mega Man teve seis jogos no NES, de 1987 a 1993, todos da Capcom."),
    (Console::Nes, "NES", "O código Konami nasceu no Gradius do NES, em 1986, e dá 30 vidas no Contra."),
    (Console::Nes, "NES", "Os arbustos e as nuvens de Super Mario Bros. são o mesmo desenho, só com outra cor, para economizar memória."),
    (Console::Nes, "NES", "Super Mario Bros. 3 tem a folha que transforma o Mario em tanuki, e o traje que o deixa voar."),
    // Super Mario / Nintendo
    (Console::Nes, "Super Mario Bros.", "Super Mario Bros. vendeu mais de 40 milhões de cópias e foi o jogo mais vendido do mundo por décadas."),
    (Console::Nes, "Super Mario Bros.", "No primeiro Super Mario Bros. existe o Mundo Menos 1, uma fase com água que dá para chegar por um bug."),
    (Console::Nes, "Donkey Kong", "O Mario estreou em Donkey Kong, em 1981, com o nome de Jumpman, e era carpinteiro, não encanador."),
    // SNES
    (Console::Snes, "SNES", "O som do Super Nintendo vem de um chip da Sony, o SPC700, projetado por Ken Kutaragi, o pai do PlayStation."),
    (Console::Snes, "SNES", "Star Fox foi o primeiro jogo com o chip Super FX, um coprocessador que desenhava gráficos 3D dentro do cartucho."),
    (Console::Snes, "SNES", "O SNES americano tem botões roxos e lilases. No Japão e na Europa, os botões eram vermelhos, amarelos, verdes e azuis."),
    (Console::Snes, "SNES", "O Super Famicom saiu em 21 de novembro de 1990. O SNES americano chegou em agosto de 1991."),
    (Console::Snes, "SNES", "O SNES vendeu cerca de 49 milhões de unidades no mundo todo."),
    (Console::Snes, "SNES", "O Mode 7 do SNES gira e estica um fundo inteiro. F-Zero e Super Mario Kart o usam para desenhar a pista."),
    (Console::Snes, "SNES", "O SNES mostra até 256 cores ao mesmo tempo, escolhidas entre 32.768."),
    (Console::Snes, "SNES", "O processador do SNES é um 65816, de 16 bits, que chega a 3,58 MHz."),
    (Console::Snes, "SNES", "O SNES tem 128 KB de RAM e 64 KB de memória de vídeo."),
    (Console::Snes, "SNES", "Assim como o NES, o SNES tem um chip de travamento nos cartuchos, o CIC, para barrar jogos sem licença."),
    (Console::Snes, "Super Mario World", "O Yoshi estreou em Super Mario World, em 1990, junto com o lançamento do Super Famicom no Japão."),
    (Console::Snes, "Super Mario World", "Super Mario World tem 96 saídas de fase, e várias delas são secretas."),
    (Console::Snes, "Super Mario Kart", "Super Mario Kart, de 1992, popularizou os jogos de corrida com itens e usa o Mode 7 para desenhar as pistas."),
    (Console::Snes, "F-Zero", "F-Zero foi um dos jogos de lançamento do SNES e mostrou o Mode 7 ao mundo."),
    (Console::Snes, "Donkey Kong Country", "Donkey Kong Country, de 1994, usava gráficos pré-renderizados em estações de trabalho Silicon Graphics."),
    (Console::Snes, "Chrono Trigger", "Chrono Trigger juntou Hironobu Sakaguchi, Yuji Horii e Akira Toriyama numa equipe que ficou conhecida como Dream Team."),
    (Console::Snes, "Super Metroid", "Super Metroid, de 1994, tem um cartucho de 24 megabits, um dos maiores do SNES."),
    (Console::Snes, "Street Fighter II", "O cartucho de Street Fighter II no SNES tinha 16 megabits e foi um dos grandes motivos para comprar o console."),
    (Console::Snes, "Final Fantasy VI", "Final Fantasy VI se chamou Final Fantasy III nos Estados Unidos."),
    (Console::Snes, "Zelda", "The Legend of Zelda: A Link to the Past, de 1991, trouxe a Master Sword e o Mundo das Trevas."),
    (Console::Snes, "EarthBound", "O guia oficial de EarthBound veio com cartões de cheirar e raspar, uma das promoções mais lembradas do SNES."),
    (Console::Snes, "Star Fox 2", "Star Fox 2 ficou pronto em 1995, mas só saiu oficialmente em 2017, no SNES Classic."),
    (Console::Snes, "Yoshi's Island", "Yoshi's Island, de 1995, usa o chip Super FX 2 para girar, esticar e animar os gráficos."),
    // PlayStation
    (Console::Psx, "PlayStation", "O PlayStation nasceu de um acordo desfeito: a Sony ia fazer um leitor de CD para o SNES, e a Nintendo desistiu."),
    (Console::Psx, "PlayStation", "O PlayStation vendeu mais de 100 milhões de unidades e foi o primeiro console a chegar nesse número."),
    (Console::Psx, "PlayStation", "O DualShock chegou em 1997 com dois analógicos e vibração, e virou o modelo de controle dos consoles seguintes."),
    (Console::Psx, "PlayStation", "O PlayStation saiu no Japão em dezembro de 1994 e nos Estados Unidos em setembro de 1995."),
    (Console::Psx, "PlayStation", "O triângulo, o círculo, o X e o quadrado foram criados por Teiyu Goto, designer da Sony."),
    (Console::Psx, "PlayStation", "No controle, o triângulo é o ponto de vista, o quadrado é um papel ou menu, e o círculo e o X são sim e não."),
    (Console::Psx, "PlayStation", "O processador do PlayStation é um MIPS R3000 a cerca de 34 MHz."),
    (Console::Psx, "PlayStation", "O PlayStation tem 2 MB de RAM e 1 MB de memória de vídeo."),
    (Console::Psx, "PlayStation", "Nos jogos do PlayStation as texturas tremem e os vértices balançam, porque o console não corrige a perspectiva."),
    (Console::Psx, "PlayStation", "Um CD do PlayStation guarda 650 MB, mais de 100 vezes um cartucho comum de SNES."),
    (Console::Psx, "PlayStation", "O Memory Card original do PlayStation guarda 15 blocos, e cada save usa um ou mais deles."),
    (Console::Psx, "PlayStation", "Sem nenhum CD de jogo, o PlayStation abre um tocador de CD de música e o gerenciador do Memory Card."),
    (Console::Psx, "PlayStation", "O PS one, uma versão menor do console, saiu em 2000, e o PlayStation só deixou de ser fabricado em 2006."),
    (Console::Psx, "Final Fantasy VII", "Final Fantasy VII ocupa 3 CDs no PlayStation, e foi o jogo que levou os RPGs japoneses ao grande público no Ocidente."),
    (Console::Psx, "Crash Bandicoot", "Crash Bandicoot foi feito pela Naughty Dog para ser o mascote do PlayStation."),
    (Console::Psx, "Resident Evil", "Resident Evil, de 1996, popularizou o termo survival horror, usado pela Capcom para o jogo."),
    (Console::Psx, "Resident Evil 2", "Resident Evil 2 veio em 2 discos, um para a história do Leon e outro para a da Claire."),
    (Console::Psx, "Metal Gear Solid", "Metal Gear Solid, de 1998, foi dirigido por Hideo Kojima e levou o jogo de infiltração ao 3D."),
    (Console::Psx, "Gran Turismo", "Gran Turismo vendeu mais de 10 milhões de cópias no PlayStation."),
    (Console::Psx, "Ridge Racer", "Ridge Racer foi um dos jogos de lançamento do PlayStation no Japão."),
    (Console::Psx, "Tekken 3", "Tekken 3, de 1997, vendeu mais de 8 milhões de cópias e foi um dos jogos mais vendidos do PlayStation."),
    (Console::Psx, "Castlevania SotN", "Castlevania: Symphony of the Night, de 1997, ajudou a criar o estilo metroidvania."),
    (Console::Psx, "Silent Hill", "Em Silent Hill, a névoa densa ajuda a esconder o limite de distância do desenho do PlayStation."),
    (Console::Psx, "Tomb Raider", "Tomb Raider, de 1996, fez da Lara Croft um dos primeiros grandes ícones dos jogos em 3D."),
    (Console::Psx, "PaRappa", "PaRappa the Rapper, de 1996, foi um dos primeiros jogos de ritmo e o rapper era um cachorro de papel."),
    (Console::Psx, "Wipeout", "Wipeout, de 1995, teve trilha eletrônica e visual de agência de design, e ajudou o PlayStation a parecer um console adulto."),
    // Mega Drive
    (Console::Genesis, "Mega Drive", "O Mega Drive saiu no Japão em 1988. Nos Estados Unidos, ele se chamou Genesis e chegou em 1989."),
    (Console::Genesis, "Mega Drive", "O Mega Drive tem um Motorola 68000 a 7,6 MHz, e um Z80 que cuida do som."),
    (Console::Genesis, "Mega Drive", "O Mega Drive vendeu cerca de 30 milhões de unidades no mundo todo."),
    (Console::Genesis, "Mega Drive", "No Brasil, o Mega Drive foi vendido pela Tec Toy, e fez enorme sucesso por aqui."),
    (Console::Genesis, "Mega Drive", "O som do Mega Drive vem do chip Yamaha YM2612, com 6 canais de síntese FM."),
    (Console::Genesis, "Mega Drive", "O Mega Drive tem 64 KB de RAM e 64 KB de memória de vídeo."),
    (Console::Genesis, "Sonic", "O Sonic foi criado para ser o mascote da Sega e rivalizar com o Mario, com a velocidade como marca."),
    (Console::Genesis, "Sonic", "Sonic the Hedgehog saiu em 1991 e passou a vir junto com o Mega Drive nos Estados Unidos."),
    (Console::Genesis, "Sonic 2", "Sonic 2 foi lançado no mundo todo no mesmo dia, 24 de novembro de 1992, e a Sega chamou a data de Sonic 2sday."),
    (Console::Genesis, "Streets of Rage 2", "Streets of Rage 2 tem uma trilha eletrônica de Yuzo Koshiro, lembrada até hoje."),
    (Console::Genesis, "Mortal Kombat", "No Mega Drive, o Mortal Kombat tinha um código para ativar o sangue que a versão do SNES não tinha."),
    (Console::Genesis, "Altered Beast", "Altered Beast acompanhava o Genesis nos Estados Unidos no lançamento, antes de o Sonic assumir esse lugar."),
    (Console::Genesis, "Ecco the Dolphin", "Ecco the Dolphin, de 1992, tem um golfinho como protagonista e uma ficção científica bem séria."),
    // Mais NES
    (Console::Nes, "Super Mario Bros.", "O cartucho de Super Mario Bros. tem só 40 KB entre programa e gráficos, menos que uma foto pequena de hoje."),
    (Console::Nes, "Duck Hunt", "Em Duck Hunt, o cachorro ri de você quando você erra os dois tiros, e muita gente nunca perdoou."),
    (Console::Nes, "Zelda", "Depois de zerar The Legend of Zelda, a Segunda Aventura muda o mapa e as masmorras e deixa tudo mais difícil."),
    (Console::Nes, "Punch-Out!!", "Em 1990, o Mike Tyson's Punch-Out!! virou Punch-Out!!: o último chefe saiu e entrou o Mr. Dream."),
    (Console::Nes, "Super Mario Bros. 2", "O Super Mario Bros. 2 americano é o Doki Doki Panic, um jogo japonês que ganhou o Mario e os amigos."),
    (Console::Nes, "Excitebike", "Excitebike, de 1984, deixa você montar as suas próprias pistas."),
    (Console::Nes, "Tetris", "O Tetris do NES saiu em 1989 e foi uma das versões mais jogadas do clássico."),
    // Mais SNES
    (Console::Snes, "Secret of Mana", "Secret of Mana, de 1993, deixa 3 pessoas jogarem juntas, com o adaptador Super Multitap."),
    (Console::Snes, "Killer Instinct", "Killer Instinct, de 1995, usava personagens pré-renderizados em 3D, como Donkey Kong Country."),
    (Console::Snes, "Mortal Kombat", "No SNES, o primeiro Mortal Kombat trocou o sangue por suor, porque a Nintendo não aceitava violência."),
    (Console::Snes, "Contra III", "Contra III: The Alien Wars tem fases vistas de cima que usam o Mode 7 para girar o cenário."),
    (Console::Snes, "Super Mario RPG", "Super Mario RPG, de 1996, foi feito pela Square, a empresa de Final Fantasy, em parceria com a Nintendo."),
    (Console::Snes, "Kirby Super Star", "Kirby Super Star, de 1996, reúne vários jogos numa só caixa, de aventura a corrida."),
    (Console::Snes, "Super Mario All-Stars", "Super Mario All-Stars, de 1993, refez quatro jogos do NES com gráficos e música de 16 bits."),
    (Console::Snes, "Mega Man X", "Mega Man X, de 1993, foi a estreia do Mega Man no SNES e trouxe o Zero, o dash e a escalada de paredes."),
    (Console::Snes, "Zelda", "Em A Link to the Past, sem a Moon Pearl o Link vira um coelho quando entra no Mundo das Trevas."),
    // Mais PlayStation
    (Console::Psx, "Final Fantasy", "Final Fantasy VII, VIII e IX saíram todos no PlayStation, uma sequência rara de três jogos da série num só console."),
    (Console::Psx, "Spyro", "Spyro the Dragon, de 1998, foi feito pela Insomniac Games e virou um dos mascotes do PlayStation."),
    (Console::Psx, "Metal Gear Solid", "Em Metal Gear Solid, o Psycho Mantis lê o seu Memory Card e faz o controle vibrar para provar seus poderes."),
    (Console::Psx, "PlayStation", "Existe um protótipo do 'Nintendo PlayStation', um aparelho da Sony com entrada para cartuchos de SNES."),
    (Console::Psx, "Ape Escape", "Ape Escape, de 1999, foi o primeiro jogo que exigia o controle DualShock, com os dois analógicos."),
    // Mais Mega Drive
    (Console::Genesis, "Sonic 3", "Sonic 3, de 1994, usa a bateria do cartucho para salvar o seu progresso."),
    (Console::Genesis, "Sonic & Knuckles", "O cartucho de Sonic & Knuckles tem uma entrada em cima, a lock-on, para encaixar outros jogos do Sonic."),
    (Console::Genesis, "Phantasy Star IV", "Phantasy Star IV, de 1993, tem um cartucho de 24 megabits, um dos maiores do Mega Drive."),
    (Console::Genesis, "Gunstar Heroes", "Gunstar Heroes, de 1993, é um dos jogos de tiro mais elogiados do Mega Drive, feito pela Treasure."),
    (Console::Genesis, "Mega Drive", "O Mega Drive tem um chip de som extra, o SN76489, o mesmo do Master System."),
    (Console::Genesis, "Mega Drive", "O Mega Drive roda jogos do Master System com um adaptador, o Power Base Converter."),
    (Console::Genesis, "Virtua Racing", "Virtua Racing, de 1994, usa o chip SVP dentro do cartucho do Mega Drive para desenhar gráficos 3D."),
];

/// Quantas curiosidades o boot sorteia: as dos consoles e as dos jogos.
pub fn boot_len() -> usize {
    FACTS.len() + GAMES.len()
}

/// A curiosidade `n` do boot (etiqueta, texto): primeiro as dos consoles,
/// depois as dos jogos, com a etiqueta "Jogos de <console>".
pub fn boot_fact(n: usize) -> (String, &'static str) {
    let n = n % boot_len();
    if let Some(&(_, tag, text)) = FACTS.get(n) {
        return (tag.to_string(), text);
    }
    let (console, _, text) = GAMES[n - FACTS.len()];
    let tag = FACTS.iter().find(|f| f.0 == console).map_or("", |f| f.1);
    (format!("Jogos de {tag}"), text)
}

/// O nome do jogo sem região, sem ", The" e só com letras e números, para
/// casar com as chaves de `GAMES` (`Legend of Zelda, The - A Link to the Past`
/// vira `legendofzeldaalinktothepast`).
#[cfg(test)]
pub fn norm(title: &str) -> String {
    let t = title.to_lowercase().replace(", the", "");
    let t = t.strip_prefix("the ").unwrap_or(&t);
    t.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Uma curiosidade do próprio jogo, se houver (várias: `n` escolhe).
#[cfg(test)]
pub fn for_game(console: Console, title: &str, n: usize) -> Option<&'static str> {
    let key = norm(title);
    let hits: Vec<&str> = GAMES.iter().filter(|g| g.0 == console && g.1.contains(&key.as_str())).map(|g| g.2).collect();
    (!hits.is_empty()).then(|| hits[n % hits.len()])
}

/// (console, nomes do jogo já normalizados por `norm`, texto).
const GAMES: &[(Console, &[&str], &str)] = &[
    // NES
    (Console::Nes, &["supermariobros"], "O cartucho de Super Mario Bros. tem só 40 KB entre programa e gráficos, menos que uma foto pequena de hoje."),
    (Console::Nes, &["supermariobros"], "Os arbustos e as nuvens de Super Mario Bros. são o mesmo desenho, só com outra cor, para economizar memória."),
    (Console::Nes, &["supermariobros"], "No primeiro Super Mario Bros. existe o Mundo Menos 1, uma fase com água que dá para chegar por um bug."),
    (Console::Nes, &["supermariobros2"], "O Super Mario Bros. 2 americano é o Doki Doki Panic, um jogo japonês que ganhou o Mario e os amigos."),
    (Console::Nes, &["supermariobros2"], "No Super Mario Bros. 2 americano, você escolhe entre Mario, Luigi, Toad e a Princesa Peach, cada um com um jeito de pular."),
    (Console::Nes, &["supermariobros3"], "Em Super Mario Bros. 3 o Mario guarda itens de reserva para usar depois, direto no mapa do mundo."),
    (Console::Nes, &["supermariobros3"], "Super Mario Bros. 3 tem a folha que transforma o Mario em tanuki, e o traje que o deixa voar."),
    (Console::Nes, &["legendofzelda"], "The Legend of Zelda foi o primeiro cartucho de NES com bateria interna para guardar o seu progresso."),
    (Console::Nes, &["legendofzelda"], "Depois de zerar The Legend of Zelda, a Segunda Aventura muda o mapa e as masmorras e deixa tudo mais difícil."),
    (Console::Nes, &["zeldaiitheadventureoflink", "legendofzeldaiitheadventureoflink"], "Zelda II: The Adventure of Link é visto de lado e tem pontos de experiência, bem diferente do primeiro Zelda."),
    (Console::Nes, &["zeldaiitheadventureoflink", "legendofzeldaiitheadventureoflink"], "Zelda II tem vidas extras, algo que nenhum outro Zelda principal usou."),
    (Console::Nes, &["metroid"], "Em Metroid, quem zera o jogo bem rápido descobre no final que a Samus Aran é uma mulher."),
    (Console::Nes, &["metroid"], "Em Metroid, a senha JUSTIN BAILEY faz a Samus aparecer sem a armadura."),
    (Console::Nes, &["kidicarus"], "Kid Icarus e Metroid saíram em 1986 e foram feitos pela mesma equipe da Nintendo."),
    (Console::Nes, &["kidicarus"], "Kid Icarus usa a mitologia grega, com a deusa Palutena e a vilã Medusa."),
    (Console::Nes, &["castlevania"], "Castlevania, de 1986, apresentou o Simon Belmont e o chicote Vampire Killer."),
    (Console::Nes, &["castlevania"], "Castlevania é inspirado nos filmes de terror clássicos, com Drácula, o monstro de Frankenstein e a Medusa pelo caminho."),
    (Console::Nes, &["megaman"], "No primeiro Mega Man, de 1987, você escolhe a ordem dos chefes, e cada um dá uma arma nova ao herói."),
    (Console::Nes, &["megaman"], "O Mega Man se chama Rockman no Japão, e o nome mudou para os Estados Unidos."),
    (Console::Nes, &["contra"], "O código Konami dá 30 vidas no Contra: cima, cima, baixo, baixo, esquerda, direita, esquerda, direita, B, A."),
    (Console::Nes, &["contra"], "Contra foi baseado num fliperama da Konami de 1987 e chegou ao NES em 1988."),
    (Console::Nes, &["gradius"], "O código Konami nasceu no Gradius do NES, em 1986, e depois apareceu em vários outros jogos da empresa."),
    (Console::Nes, &["gradius"], "Em Gradius, a barra de poder deixa você escolher a melhoria que quer pegar, como velocidade, míssil ou laser."),
    (Console::Nes, &["miketysonspunchout", "punchout"], "Em 1990, o Mike Tyson's Punch-Out!! virou Punch-Out!!: o último chefe saiu e entrou o Mr. Dream."),
    (Console::Nes, &["miketysonspunchout", "punchout"], "No Punch-Out!!, o pequeno Little Mac enfrenta oponentes que têm padrões de ataque para decorar."),
    (Console::Nes, &["duckhunt"], "Em Duck Hunt, o cachorro ri de você quando você erra os dois tiros, e muita gente nunca perdoou."),
    (Console::Nes, &["duckhunt"], "Duck Hunt usa a Zapper, que lê a tela por um sensor de luz, e por isso só funciona em TVs de tubo."),
    (Console::Nes, &["excitebike"], "Excitebike, de 1984, deixa você montar as suas próprias pistas."),
    (Console::Nes, &["excitebike"], "Em Excitebike, a moto esquenta com o turbo, e se passar do limite o motor trava."),
    (Console::Nes, &["kirbysadventure"], "Kirby's Adventure, de 1993, foi um dos últimos grandes jogos do NES e usava um chip extra, o MMC3, no cartucho."),
    (Console::Nes, &["kirbysadventure"], "Kirby's Adventure é o primeiro jogo em que o Kirby copia as habilidades dos inimigos."),
    (Console::Nes, &["finalfantasy"], "Segundo o criador Hironobu Sakaguchi, o nome Final Fantasy veio de que, se o jogo fracassasse, seria o último dele."),
    (Console::Nes, &["finalfantasy"], "O Final Fantasy do NES foi o primeiro da série e tem uma equipe de quatro heróis, os Guerreiros da Luz."),
    (Console::Nes, &["donkeykong"], "O Mario estreou em Donkey Kong, em 1981, com o nome de Jumpman, e era carpinteiro, não encanador."),
    (Console::Nes, &["donkeykong"], "Donkey Kong foi o primeiro grande jogo de Shigeru Miyamoto, o criador do Mario e do Zelda."),
    (Console::Nes, &["battletoads"], "Battletoads é famoso por ser muito difícil, principalmente na fase das motos."),
    (Console::Nes, &["battletoads"], "Battletoads foi criado pela Rare para competir com as Tartarugas Ninja."),
    (Console::Nes, &["ducktales"], "DuckTales, da Capcom, tem a Moon Theme, uma das músicas mais lembradas do NES."),
    (Console::Nes, &["ducktales"], "DuckTales, da Capcom, é baseado no desenho animado do Tio Patinhas e foi lançado em 1989."),
    (Console::Nes, &["ninjagaiden"], "Ninja Gaiden tem cenas de animação entre as fases, uma novidade rara no NES."),
    (Console::Nes, &["ninjagaiden"], "Ninja Gaiden se chama Ninja Ryukenden no Japão."),
    (Console::Nes, &["metalgear"], "O primeiro Metal Gear, de 1987, foi criado por Hideo Kojima para o MSX2 e depois adaptado para o NES."),
    (Console::Nes, &["metalgear"], "A versão de NES do Metal Gear foi feita por outra equipe da Konami, sem o Kojima."),
    (Console::Nes, &["tetris"], "O Tetris do NES saiu em 1989 e foi uma das versões mais jogadas do clássico."),
    (Console::Nes, &["tetris"], "O Tetris tem a música Korobeiniki, uma canção folclórica russa."),
    // SNES
    (Console::Snes, &["supermarioworld"], "O Yoshi estreou em Super Mario World, em 1990, junto com o lançamento do Super Famicom no Japão."),
    (Console::Snes, &["supermarioworld"], "Super Mario World tem 96 saídas de fase, e várias delas são secretas."),
    (Console::Snes, &["supermarioworld2yoshisisland"], "Yoshi's Island, de 1995, usa o chip Super FX 2 para girar, esticar e animar os gráficos."),
    (Console::Snes, &["supermarioworld2yoshisisland"], "Yoshi's Island tem um visual que imita desenho de giz de cera e lápis de cor."),
    (Console::Snes, &["supermariokart"], "Super Mario Kart, de 1992, popularizou os jogos de corrida com itens e usa o Mode 7 para desenhar as pistas."),
    (Console::Snes, &["supermariokart"], "Super Mario Kart é jogado em tela dividida, para 1 ou 2 jogadores."),
    (Console::Snes, &["fzero"], "F-Zero foi um dos jogos de lançamento do SNES e mostrou o Mode 7 ao mundo."),
    (Console::Snes, &["fzero"], "F-Zero se passa no ano 2560, em corridas de carros flutuantes, e criou o Captain Falcon."),
    (Console::Snes, &["donkeykongcountry"], "Donkey Kong Country, de 1994, usava gráficos pré-renderizados em estações de trabalho Silicon Graphics."),
    (Console::Snes, &["donkeykongcountry"], "Donkey Kong Country vendeu mais de 9 milhões de cópias e foi um dos jogos mais vendidos do SNES."),
    (Console::Snes, &["chronotrigger"], "Chrono Trigger juntou Hironobu Sakaguchi, Yuji Horii e Akira Toriyama numa equipe que ficou conhecida como Dream Team."),
    (Console::Snes, &["chronotrigger"], "Chrono Trigger tem mais de 10 finais diferentes, que dependem de quando você enfrenta o chefe final."),
    (Console::Snes, &["supermetroid"], "Super Metroid, de 1994, tem um cartucho de 24 megabits, um dos maiores do SNES."),
    (Console::Snes, &["supermetroid"], "O final de Super Metroid muda conforme o tempo que você leva para zerar o jogo."),
    (Console::Snes, &["streetfighteriitheworldwarrior", "streetfighteriiturbo", "streetfighteriiturbohypefighting"], "O cartucho de Street Fighter II no SNES tinha 16 megabits e foi um dos grandes motivos para comprar o console."),
    (Console::Snes, &["streetfighteriitheworldwarrior", "streetfighteriiturbo", "streetfighteriiturbohypefighting"], "Street Fighter II no SNES é a versão para casa do fliperama da Capcom de 1991."),
    (Console::Snes, &["finalfantasyiii", "finalfantasyvi"], "Final Fantasy VI se chamou Final Fantasy III nos Estados Unidos."),
    (Console::Snes, &["finalfantasyiii", "finalfantasyvi"], "Final Fantasy VI tem uma ópera completa no meio da história."),
    (Console::Snes, &["earthbound"], "O guia oficial de EarthBound veio com cartões de cheirar e raspar, uma das promoções mais lembradas do SNES."),
    (Console::Snes, &["earthbound"], "EarthBound se chama Mother 2 no Japão."),
    (Console::Snes, &["starfox"], "Star Fox foi o primeiro jogo com o chip Super FX, um coprocessador que desenhava gráficos 3D dentro do cartucho."),
    (Console::Snes, &["starfox"], "Star Fox saiu em 1993 e foi feito pela Nintendo com a empresa inglesa Argonaut Software."),
    (Console::Snes, &["starfox2"], "Star Fox 2 ficou pronto em 1995, mas só saiu oficialmente em 2017, no SNES Classic."),
    (Console::Snes, &["starfox2"], "Em Star Fox 2, as naves se transformam em robôs andantes."),
    (Console::Snes, &["legendofzeldaalinktothepast"], "Em A Link to the Past, sem a Moon Pearl o Link vira um coelho quando entra no Mundo das Trevas."),
    (Console::Snes, &["legendofzeldaalinktothepast"], "The Legend of Zelda: A Link to the Past, de 1991, trouxe a Master Sword e o Mundo das Trevas."),
    (Console::Snes, &["secretofmana"], "Secret of Mana, de 1993, deixa 3 pessoas jogarem juntas, com o adaptador Super Multitap."),
    (Console::Snes, &["secretofmana"], "Secret of Mana usa um menu em anel, que abre em volta do personagem."),
    (Console::Snes, &["killerinstinct"], "Killer Instinct, de 1995, usava personagens pré-renderizados em 3D, como Donkey Kong Country."),
    (Console::Snes, &["killerinstinct"], "Killer Instinct tem combos longos, e os ultra combos são uma marca do jogo."),
    (Console::Snes, &["mortalkombat"], "No SNES, o primeiro Mortal Kombat trocou o sangue por suor, porque a Nintendo não aceitava violência."),
    (Console::Snes, &["mortalkombat"], "Mortal Kombat usa atores reais digitalizados, o que deu aos lutadores um visual realista para a época."),
    (Console::Snes, &["contraiiithealienwars", "contraiii"], "Contra III: The Alien Wars tem fases vistas de cima que usam o Mode 7 para girar o cenário."),
    (Console::Snes, &["contraiiithealienwars", "contraiii"], "Contra III: The Alien Wars se chama Contra Spirits no Japão."),
    (Console::Snes, &["supermariorpglegendofthesevenstars", "supermariorpg"], "Super Mario RPG, de 1996, foi feito pela Square, a empresa de Final Fantasy, em parceria com a Nintendo."),
    (Console::Snes, &["supermariorpglegendofthesevenstars", "supermariorpg"], "Em Super Mario RPG, o Bowser vira parte do grupo do Mario."),
    (Console::Snes, &["kirbysuperstar"], "Kirby Super Star, de 1996, reúne vários jogos numa só caixa, de aventura a corrida."),
    (Console::Snes, &["kirbysuperstar"], "Kirby Super Star tem a Gourmet Race, uma corrida de comida contra o Rei Dedede."),
    (Console::Snes, &["kirbysdreamland3"], "Kirby's Dream Land 3 tem um visual que imita desenho de giz de cera."),
    (Console::Snes, &["kirbysdreamland3"], "Kirby's Dream Land 3 tem amigos animais, como o Rick, o Kine e o Coo."),
    (Console::Snes, &["supermarioallstars", "supermarioallstarssupermarioworld"], "Super Mario All-Stars, de 1993, refez quatro jogos do NES com gráficos e música de 16 bits."),
    (Console::Snes, &["supermarioallstars", "supermarioallstarssupermarioworld"], "O Super Mario All-Stars traz o Lost Levels, a continuação difícil que antes só tinha saído no Japão."),
    (Console::Snes, &["megamanx"], "Mega Man X, de 1993, foi a estreia do Mega Man no SNES e trouxe o Zero, o dash e a escalada de paredes."),
    (Console::Snes, &["megamanx"], "O Mega Man X tem cápsulas escondidas do Dr. Light que dão melhorias ao herói."),
    (Console::Snes, &["supercastlevaniaiv"], "Em Super Castlevania IV, o chicote do Simon chicoteia em 8 direções e balança em ganchos."),
    (Console::Snes, &["supercastlevaniaiv"], "Super Castlevania IV refaz o primeiro Castlevania, mas com gráficos e música de 16 bits."),
    (Console::Snes, &["pilotwings"], "Pilotwings foi um dos jogos de lançamento do SNES e usa o Mode 7 para mostrar o chão durante o voo."),
    (Console::Snes, &["pilotwings"], "Em Pilotwings, você voa de asa-delta, paraquedas, mochila foguete e helicóptero."),
    (Console::Snes, &["actraiser"], "ActRaiser mistura fases de ação com fases em que você, como uma divindade, ajuda uma cidade a crescer."),
    (Console::Snes, &["actraiser"], "ActRaiser foi feito pela Quintet, com música de Yuzo Koshiro."),
    (Console::Snes, &["stuntracefx"], "Stunt Race FX usa o chip Super FX para desenhar gráficos 3D de corrida no cartucho."),
    (Console::Snes, &["stuntracefx"], "Stunt Race FX saiu em 1994, já perto do fim da vida do SNES."),
    (Console::Snes, &["adventuresofbatmanrobin"], "The Adventures of Batman & Robin, da Konami, é baseado na série animada do Batman de 1992."),
    (Console::Snes, &["adventuresofbatmanrobin"], "O jogo do Batman & Robin tem fases de Batmóvel e de Batwing, além das de plataforma."),
    (Console::Snes, &["aerofighters"], "Aero Fighters, da Video System, é um jogo de tiro vertical que veio dos fliperamas."),
    (Console::Snes, &["aerofighters"], "Em Aero Fighters, cada piloto vem de um país e tem uma nave própria."),
    // PlayStation
    (Console::Psx, &["crashbandicoot"], "Crash Bandicoot foi feito pela Naughty Dog para ser o mascote do PlayStation."),
    (Console::Psx, &["crashbandicoot"], "O primeiro Crash Bandicoot, de 1996, se passa nas Ilhas Wumpa e tem visual todo em 3D."),
    (Console::Psx, &["crashbandicoot2cortexstrikesback"], "Crash Bandicoot 2 trouxe a Coco Bandicoot e as fases em que você corre de um urso polar."),
    (Console::Psx, &["crashbandicoot2cortexstrikesback"], "Em Crash Bandicoot 2, uma sala central, a Warp Room, leva a todas as fases."),
    (Console::Psx, &["crashbandicootwarped", "crashbandicoot3warped"], "Em Crash Bandicoot: Warped o Crash viaja no tempo e ganha poderes novos, como o pulo duplo."),
    (Console::Psx, &["crashbandicootwarped", "crashbandicoot3warped"], "Crash Bandicoot: Warped tem fases de jet ski, de moto e até de montaria num filhote de T-Rex."),
    (Console::Psx, &["crashteamracing"], "Crash Team Racing, de 1999, foi a resposta do PlayStation ao Mario Kart."),
    (Console::Psx, &["crashteamracing"], "Crash Team Racing tem o modo Aventura, com chefes e um mundo para explorar."),
    (Console::Psx, &["spyrothedragon"], "Spyro the Dragon, de 1998, foi feito pela Insomniac Games e virou um dos mascotes do PlayStation."),
    (Console::Psx, &["spyrothedragon"], "Em Spyro, o dragão solta fogo e dá cabeçadas, e a libélula Sparx mostra a vida dele."),
    (Console::Psx, &["residentevil"], "Resident Evil, de 1996, popularizou o termo survival horror, usado pela Capcom para o jogo."),
    (Console::Psx, &["residentevil"], "Resident Evil tem uma das falas mais famosas dos jogos: o 'Jill sandwich'."),
    (Console::Psx, &["residentevil2"], "Resident Evil 2 veio em 2 discos, um para a história do Leon e outro para a da Claire."),
    (Console::Psx, &["residentevil2"], "Em Resident Evil 2, jogar com o Leon e depois com a Claire mostra o outro lado da história, no chamado segundo cenário."),
    (Console::Psx, &["metalgearsolid"], "Metal Gear Solid, de 1998, foi dirigido por Hideo Kojima e levou o jogo de infiltração ao 3D."),
    (Console::Psx, &["metalgearsolid"], "Em Metal Gear Solid, o Psycho Mantis lê o seu Memory Card e faz o controle vibrar para provar seus poderes."),
    (Console::Psx, &["granturismo"], "Gran Turismo vendeu mais de 10 milhões de cópias no PlayStation e tem mais de 140 carros."),
    (Console::Psx, &["granturismo"], "Gran Turismo foi feito pela Polyphony Digital, estúdio de Kazunori Yamauchi."),
    (Console::Psx, &["granturismo2"], "Gran Turismo 2 tem mais de 500 carros, e vinha em 2 discos, um para cada modo."),
    (Console::Psx, &["granturismo2"], "Gran Turismo 2 trouxe corridas de rali, em pistas de terra e neve."),
    (Console::Psx, &["finalfantasyvii"], "Final Fantasy VII ocupa 3 CDs no PlayStation, e foi o jogo que levou os RPGs japoneses ao grande público no Ocidente."),
    (Console::Psx, &["finalfantasyvii"], "Final Fantasy VII foi o primeiro da série em 3D, e saiu em 1997."),
    (Console::Psx, &["finalfantasyviii"], "Final Fantasy VIII tem o Triple Triad, um jogo de cartas para jogar com os personagens do mundo."),
    (Console::Psx, &["finalfantasyviii"], "Final Fantasy VIII tem as Guardian Forces, criaturas que você invoca e acopla aos personagens."),
    (Console::Psx, &["finalfantasyix"], "Final Fantasy IX, de 2000, foi o último da série no PlayStation e volta ao estilo de fantasia clássica."),
    (Console::Psx, &["finalfantasyix"], "Final Fantasy IX saiu em 2000, o mesmo ano em que o PlayStation 2 estreou no Japão."),
    (Console::Psx, &["tekken3"], "Tekken 3, de 1997, vendeu mais de 8 milhões de cópias e foi um dos jogos mais vendidos do PlayStation."),
    (Console::Psx, &["tekken3"], "Tekken 3 tem o Tekken Force, um modo de briga de rua em 4 fases."),
    (Console::Psx, &["ridgeracer"], "Ridge Racer foi um dos jogos de lançamento do PlayStation no Japão."),
    (Console::Psx, &["ridgeracer"], "Em Ridge Racer, dá para jogar um minijogo de Galaxian enquanto o jogo carrega."),
    (Console::Psx, &["tombraider"], "Tomb Raider, de 1996, fez da Lara Croft um dos primeiros grandes ícones dos jogos em 3D."),
    (Console::Psx, &["tombraider"], "Em Tomb Raider, a mansão da Lara serve de treino, e você pode explorá-la inteira."),
    (Console::Psx, &["castlevaniasymphonyofthenight"], "Castlevania: Symphony of the Night, de 1997, ajudou a criar o estilo metroidvania."),
    (Console::Psx, &["castlevaniasymphonyofthenight"], "O castelo de Symphony of the Night tem uma versão invertida, de cabeça para baixo, que você explora depois."),
    (Console::Psx, &["silenthill"], "Em Silent Hill, a névoa densa ajuda a esconder o limite de distância do desenho do PlayStation."),
    (Console::Psx, &["silenthill"], "Em Silent Hill, o rádio do herói chia quando há monstros por perto."),
    (Console::Psx, &["parappatherapper"], "PaRappa the Rapper, de 1996, foi um dos primeiros jogos de ritmo e o rapper era um cachorro de papel."),
    (Console::Psx, &["parappatherapper"], "Em PaRappa, o professor de karatê é uma cebola, o Chop Chop Master Onion."),
    (Console::Psx, &["wipeout"], "Wipeout, de 1995, teve trilha eletrônica e visual de agência de design, e ajudou o PlayStation a parecer um console adulto."),
    (Console::Psx, &["wipeout"], "Wipeout se passa em 2052, em corridas de naves antigravidade."),
    (Console::Psx, &["apeescape"], "Ape Escape, de 1999, foi o primeiro jogo que exigia o controle DualShock, com os dois analógicos."),
    (Console::Psx, &["apeescape"], "Em Ape Escape, o herói Spike captura macacos com uma rede."),
    (Console::Psx, &["tonyhawksproskater2"], "Tony Hawk's Pro Skater 2 introduziu o manual e o editor de parques da série."),
    (Console::Psx, &["tonyhawksproskater2"], "Em Tony Hawk's Pro Skater 2, você pode criar o seu próprio skatista."),
    (Console::Psx, &["medalofhonor"], "Medal of Honor nasceu de uma ideia de Steven Spielberg, e foi feito pela DreamWorks Interactive."),
    (Console::Psx, &["medalofhonor"], "Medal of Honor se passa na Segunda Guerra Mundial, e o herói é o tenente Jimmy Patterson."),
    (Console::Psx, &["finalfantasytactics"], "Final Fantasy Tactics, de 1997, é um RPG tático que se passa em Ivalice, o mundo usado depois em Final Fantasy XII."),
    (Console::Psx, &["finalfantasytactics"], "A trilha de Final Fantasy Tactics é de Hitoshi Sakimoto e Masaharu Iwata."),
    (Console::Psx, &["chronocross"], "Chrono Cross, de 2000, é a continuação de Chrono Trigger e tem dezenas de personagens para recrutar."),
    (Console::Psx, &["chronocross"], "Chrono Cross tem dois mundos paralelos, o Home e o Another."),
    (Console::Psx, &["vagrantstory"], "Vagrant Story foi dirigido por Yasumi Matsuno, o mesmo de Final Fantasy Tactics."),
    (Console::Psx, &["vagrantstory"], "Vagrant Story se passa quase todo na cidade em ruínas de Lea Monde."),
    (Console::Psx, &["xenogears"], "Xenogears mistura RPG e robôs gigantes, os Gears, e ocupa 2 CDs."),
    (Console::Psx, &["xenogears"], "Xenogears foi o primeiro jogo da série Xeno, criada por Tetsuya Takahashi."),
    (Console::Psx, &["dinocrisis"], "Dino Crisis, da Capcom, foi feito pela equipe de Resident Evil, trocando zumbis por dinossauros."),
    (Console::Psx, &["dinocrisis"], "Em Dino Crisis, a heroína é a agente Regina, e o jogo se passa numa ilha."),
    (Console::Psx, &["parasiteeve"], "Parasite Eve mistura RPG e terror, e é baseado num romance japonês."),
    (Console::Psx, &["parasiteeve"], "Parasite Eve se passa em Nova York, e a heroína é a policial Aya Brea."),
    (Console::Psx, &["medievil"], "MediEvil traz o Sir Daniel Fortesque, um cavaleiro esqueleto que volta à vida."),
    (Console::Psx, &["medievil"], "O MediEvil lembra o estilo dos filmes de terror de Tim Burton."),
    (Console::Psx, &["legendofdragoon"], "The Legend of Dragoon vem em 4 CDs."),
    (Console::Psx, &["legendofdragoon"], "Em The Legend of Dragoon, os ataques exigem apertar botões no tempo certo."),
    (Console::Psx, &["suikoden"], "Suikoden tem 108 personagens para recrutar, as Estrelas do Destino."),
    (Console::Psx, &["suikoden"], "Em Suikoden, o seu castelo é a base do grupo e cresce a cada recruta."),
    (Console::Psx, &["bushidoblade"], "Bushido Blade não tem barra de vida: um golpe bem dado pode acabar com a luta."),
    (Console::Psx, &["bushidoblade"], "Bushido Blade tem cenários grandes e livres, em vez de arenas fechadas."),
    (Console::Psx, &["jumpingflash"], "Jumping Flash, de 1995, foi um dos primeiros jogos de plataforma em 3D e em primeira pessoa."),
    (Console::Psx, &["jumpingflash"], "Em Jumping Flash, o herói é um robô-coelho, o Robbit."),
    (Console::Psx, &["oddworldabesoddysee"], "Em Oddworld: Abe's Oddysee, você fala com os outros personagens por um sistema chamado GameSpeak."),
    (Console::Psx, &["oddworldabesoddysee"], "Abe's Oddysee foi o primeiro jogo da série Oddworld, em 1997."),
    (Console::Psx, &["rayman"], "Rayman, da Ubisoft, saiu em 1995 e tem visual de desenho animado, todo feito à mão."),
    (Console::Psx, &["rayman"], "O Rayman não tem braços nem pernas ligados ao corpo."),
    (Console::Psx, &["megamanx4"], "Mega Man X4 tem abertura em animação e saiu no PlayStation e no Saturn."),
    (Console::Psx, &["megamanx4"], "Em Mega Man X4, dá para jogar com o Zero e a sua espada, com uma história própria."),
    // Mega Drive
    (Console::Genesis, &["sonicthehedgehog"], "Sonic the Hedgehog saiu em 1991 e passou a vir junto com o Mega Drive nos Estados Unidos."),
    (Console::Genesis, &["sonicthehedgehog"], "A música de Sonic the Hedgehog é de Masato Nakamura, da banda japonesa Dreams Come True."),
    (Console::Genesis, &["sonicthehedgehog2"], "Sonic 2 foi lançado no mundo todo no mesmo dia, 24 de novembro de 1992, e a Sega chamou a data de Sonic 2sday."),
    (Console::Genesis, &["sonicthehedgehog2"], "Sonic 2 apresenta o Tails, o raposinho de duas caudas."),
    (Console::Genesis, &["sonicthehedgehog3"], "Sonic 3, de 1994, usa a bateria do cartucho para salvar o seu progresso."),
    (Console::Genesis, &["sonicthehedgehog3"], "Sonic 3 foi dividido em dois cartuchos, e a segunda parte virou Sonic & Knuckles."),
    (Console::Genesis, &["sonicknuckles", "sonicandknuckles"], "O cartucho de Sonic & Knuckles tem uma entrada em cima, a lock-on, para encaixar outros jogos do Sonic."),
    (Console::Genesis, &["sonicknuckles", "sonicandknuckles"], "Com o lock-on, dá para jogar com o Knuckles dentro de Sonic 2."),
    (Console::Genesis, &["streetsofrage2"], "Streets of Rage 2 tem uma trilha eletrônica de Yuzo Koshiro, lembrada até hoje."),
    (Console::Genesis, &["streetsofrage2"], "Streets of Rage 2 tem os lutadores Axel, Blaze, Max e Skate."),
    (Console::Genesis, &["phantasystariv", "phantasystarivtheendofthemillennium"], "Phantasy Star IV, de 1993, tem um cartucho de 24 megabits, um dos maiores do Mega Drive."),
    (Console::Genesis, &["phantasystariv", "phantasystarivtheendofthemillennium"], "Phantasy Star IV conta partes da história em quadrinhos, como num mangá."),
    (Console::Genesis, &["gunstarheroes"], "Gunstar Heroes, de 1993, é um dos jogos de tiro mais elogiados do Mega Drive, feito pela Treasure."),
    (Console::Genesis, &["gunstarheroes"], "Gunstar Heroes foi o primeiro jogo da Treasure, formada por ex-funcionários da Konami."),
    (Console::Genesis, &["mortalkombat"], "No Mega Drive, o Mortal Kombat tinha um código para ativar o sangue, que a versão do SNES não tinha."),
    (Console::Genesis, &["mortalkombat"], "O Mortal Kombat chegou aos consoles em 13 de setembro de 1993, no chamado Mortal Monday."),
    (Console::Genesis, &["alteredbeast"], "Altered Beast acompanhava o Genesis nos Estados Unidos no lançamento, antes de o Sonic assumir esse lugar."),
    (Console::Genesis, &["alteredbeast"], "Em Altered Beast, o herói vira uma fera, como um lobisomem, ao pegar orbes de espírito."),
    (Console::Genesis, &["eccothedolphin"], "Ecco the Dolphin, de 1992, tem um golfinho como protagonista e uma ficção científica bem séria."),
    (Console::Genesis, &["eccothedolphin"], "O Ecco usa o sonar para falar com outras criaturas e achar caminhos."),
    (Console::Genesis, &["goldenaxe"], "Em Golden Axe, de 1989, você escolhe entre um anão, um bárbaro e uma amazona."),
    (Console::Genesis, &["goldenaxe"], "Golden Axe foi um sucesso de fliperama da Sega em 1989, antes de ir para o Mega Drive."),
    (Console::Genesis, &["comixzone"], "Comix Zone, de 1995, se passa dentro de uma história em quadrinhos, e você pula entre os quadros."),
    (Console::Genesis, &["comixzone"], "Em Comix Zone, o herói Sketch Turner sai de dentro de um quadrinho."),
    (Console::Genesis, &["toejamearl"], "ToeJam & Earl tem dois alienígenas rappers que consertam a nave, e as fases mudam a cada partida."),
    (Console::Genesis, &["toejamearl"], "ToeJam & Earl pode ser jogado por duas pessoas, com a tela dividida."),
    (Console::Genesis, &["earthwormjim"], "Earthworm Jim tem uma minhoca com roupa espacial e foi desenhado por Doug TenNapel."),
    (Console::Genesis, &["earthwormjim"], "Earthworm Jim virou desenho animado em 1995."),
    (Console::Genesis, &["aladdin"], "O Aladdin do Mega Drive foi feito pela Virgin Games com a ajuda de animadores da Disney."),
    (Console::Genesis, &["aladdin"], "No Aladdin, você ataca com uma espada e joga maçãs, como no filme da Disney."),
    (Console::Genesis, &["vectorman"], "Vectorman usa gráficos pré-renderizados em 3D, como Donkey Kong Country fez no SNES."),
    (Console::Genesis, &["vectorman"], "Vectorman saiu em 1995 e foi feito pela BlueSky Software."),
    (Console::Genesis, &["virtuaracing"], "Virtua Racing, de 1994, usa o chip SVP dentro do cartucho do Mega Drive para desenhar gráficos 3D."),
    (Console::Genesis, &["virtuaracing"], "Virtua Racing é a versão para o Mega Drive do fliperama da Sega de 1992."),
    (Console::Genesis, &["roadrash", "roadrashii", "roadrashiii"], "Em Road Rash, você corre de moto e pode bater nos rivais com correntes e tacos."),
    (Console::Genesis, &["roadrash", "roadrashii", "roadrashiii"], "Em Road Rash, a polícia persegue os motoqueiros durante a corrida."),
    (Console::Genesis, &["nbajam"], "NBA Jam, de 1993, tem o famoso grito 'He's on fire!' quando um jogador acerta vários arremessos."),
    (Console::Genesis, &["nbajam"], "NBA Jam é jogado em duplas, de 2 contra 2."),
    (Console::Genesis, &["contrahardcorps"], "Contra: Hard Corps tem vários finais e personagens, e é bem diferente dos Contra de 8 bits."),
    (Console::Genesis, &["contrahardcorps"], "Contra: Hard Corps tem 4 personagens jogáveis, entre eles um robô e um lobisomem."),
    (Console::Genesis, &["ristar"], "Ristar, de 1995, é um dos últimos grandes jogos de plataforma do Mega Drive, e o herói agarra os inimigos com os braços."),
    (Console::Genesis, &["ristar"], "Ristar foi feito pela Sonic Team, a mesma equipe de Sonic."),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada curiosidade cabe em 3 linhas de 28 px (~55 letras por linha).
    #[test]
    fn facts_fit() {
        assert!(FACTS.len() >= 100);
        for (_, tag, text) in FACTS {
            assert!(!tag.is_empty());
            assert!(text.chars().count() <= 150, "{}: {} letras", text, text.chars().count());
        }
    }

    #[test]
    fn every_console_has_facts() {
        for c in [Console::Nes, Console::Snes, Console::Psx, Console::Genesis] {
            assert!(FACTS.iter().filter(|f| f.0 == c).count() >= 10, "{c:?}");
            assert!(!for_console(c, 7).1.is_empty());
        }
    }

    #[test]
    fn game_facts_fit_and_match() {
        for (_, keys, text) in GAMES {
            assert!(text.chars().count() <= 150, "{}: {} letras", text, text.chars().count());
            for k in *keys {
                assert_eq!(norm(k), *k, "chave não normalizada: {k}");
            }
        }
        assert!(for_game(Console::Snes, "Super Mario World", 0).is_some());
        assert!(for_game(Console::Snes, "Legend of Zelda, The - A Link to the Past", 0).is_some());
        assert!(for_game(Console::Snes, "Super Mario World 2 - Yoshi's Island", 0).unwrap().contains("Super FX 2"));
        assert!(for_game(Console::Nes, "Super Mario World", 0).is_none());
        assert!(for_game(Console::Psx, "Jogo que não existe", 0).is_none());
    }

    /// Todo jogo com curiosidade própria tem pelo menos duas.
    #[test]
    fn every_game_has_two_facts() {
        for (console, keys, _) in GAMES {
            let n = GAMES.iter().filter(|g| g.0 == *console && g.1[0] == keys[0]).count();
            assert!(n >= 2, "{console:?} {}: só {n}", keys[0]);
        }
    }

    #[test]
    fn game_facts_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (_, _, text) in GAMES {
            assert!(seen.insert(*text), "repetida: {text}");
        }
    }

    #[test]
    fn boot_pool_has_game_facts() {
        assert_eq!(boot_len(), FACTS.len() + GAMES.len());
        let (tag, text) = boot_fact(FACTS.len());
        assert!(tag.starts_with("Jogos de "), "{tag}");
        assert!(!text.is_empty());
        assert!(!boot_fact(boot_len() * 3 + 5).1.is_empty());
    }

    #[test]
    fn facts_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (_, _, text) in FACTS {
            assert!(seen.insert(*text), "repetida: {text}");
        }
    }
}
