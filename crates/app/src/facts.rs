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
    (Console::Snes, "Secret of Mana", "Secret of Mana, de 1993, deixa 3 pessoas jogarem juntas, com o adaptador Super Multitap."),
    (Console::Snes, "Killer Instinct", "Killer Instinct, de 1995, usava personagens pré-renderizados em 3D, como Donkey Kong Country."),
    (Console::Snes, "Mortal Kombat", "No SNES, o primeiro Mortal Kombat trocou o sangue por suor, porque a Nintendo não aceitava violência."),
    (Console::Snes, "Contra III", "Contra III: The Alien Wars tem fases vistas de cima que usam o Mode 7 para girar o cenário."),
    (Console::Snes, "Super Mario RPG", "Super Mario RPG, de 1996, foi feito pela Square, a empresa de Final Fantasy, em parceria com a Nintendo."),
    (Console::Snes, "Kirby Super Star", "Kirby Super Star, de 1996, reúne vários jogos numa só caixa, de aventura a corrida."),
    (Console::Snes, "Super Mario All-Stars", "Super Mario All-Stars, de 1993, refez quatro jogos do NES com gráficos e música de 16 bits."),
    (Console::Snes, "Mega Man X", "Mega Man X, de 1993, foi a estreia do Mega Man no SNES e trouxe o Zero, o dash e a escalada de paredes."),
    (Console::Snes, "Zelda", "Em A Link to the Past, sem a Moon Pearl o Link vira um coelho quando entra no Mundo das Trevas."),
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
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada curiosidade cabe em 3 linhas de 28 px (~55 letras por linha).
    #[test]
    fn facts_fit() {
        assert!(FACTS.len() >= 30);
        for (_, tag, text) in FACTS {
            assert!(!tag.is_empty());
            assert!(text.chars().count() <= 150, "{}: {} letras", text, text.chars().count());
        }
    }

    #[test]
    fn every_console_has_facts() {
        for c in Console::ALL {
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
        assert!(for_game(Console::Snes, "Jogo sem curiosidade", 0).is_none());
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
