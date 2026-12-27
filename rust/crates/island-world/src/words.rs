//! The words on the living cards: their names, why each is here, and what it does. Every word is given whole and
//! none is bent by rule: a kind and a gift bring the forms they are needed in.

use crate::deck::{Due, Open};
use crate::deed::{Deed, Target, Twist, Verb, Why};
use crate::gift::Gift;
use crate::sky::Force;
use crate::tell::capital;
use island_core::Kind;

/// The longest name and the longest words of what a card does, in letters: an invoice of Telegram's takes no more.
pub const NAME: usize = 32;
pub const EFFECT: usize = 255;

/// A gift's words: many of it, of many of it, what it does, one of it.
const fn forms(gift: Gift) -> [&'static str; 4] {
    match gift {
        Gift::Plain => ["", "", "", ""],
        Gift::Ember => ["угольные", "угольных", "Огонь им нипочём, но пьют чаще", "не боится огня"],
        Gift::Rime => ["ледяные", "ледяных", "Стужа им нипочём, но едят больше", "не мёрзнет в стужу"],
        Gift::Healer => ["целебные", "целебных", "Лечат своих рядом, но едят больше", "лечит своих"],
        Gift::Bold => ["дерзкие", "дерзких", "Хищники бегут от них, но едят больше", "не бежит от хищников"],
        Gift::Venom => ["ядовитые", "ядовитых", "Кто съест такого, тот заболеет", "ядовит для хищника"],
        Gift::Fanged => ["клыкастые", "клыкастых", "Едят траву и охотятся сами", "охотится сам"],
        Gift::Ghost => ["призрачные", "призрачных", "Подходят к добыче незаметно", "подходит незаметно"],
    }
}

/// What one with a gift does: «не боится огня».
#[must_use]
pub const fn of_one(gift: Gift) -> &'static str {
    forms(gift)[3]
}

/// A breed: «угольные олени».
#[must_use]
pub fn breed(kind: Kind, gift: Gift) -> String {
    if gift == Gift::Plain { kind.life().many.to_owned() } else { format!("{} {}", forms(gift)[0], kind.life().many) }
}

fn many(target: Target) -> String {
    match target {
        Target::Kind(kind) => kind.life().many.to_owned(),
        Target::Breed(kind, gift) => breed(kind, gift),
        Target::All | Target::Place | Target::Sky(_) => "все звери".to_owned(),
    }
}

/// How large a fire is, by the cells it burns in: a viewer knows of no cells.
const fn blaze(cells: u32) -> &'static str {
    match cells {
        0..=24 => "занялась поляна",
        25..=59 => "огонь идёт по лесу",
        _ => "огонь идёт стеной",
    }
}

/// What a card with no twist may be called: two words at most, for a third is the number of its strength.
const fn pool(deed: &Deed) -> &'static [&'static str] {
    match (deed.verb, deed.target) {
        (Verb::Shelter, _) => &["Живая стена", "Тихая поляна", "Под крылом"],
        (Verb::Heal, _) => &["Лесной лекарь", "Второе дыхание", "Живая вода"],
        (Verb::Litter, _) => if deed.good { &["Большой выводок", "Новая кровь", "Поздние дети"] } else { &["Дурное семя", "Зубастый выводок"] },
        (Verb::Come, _) if deed.good => &["Туманные гости", "Дальняя родня", "Новосёлы"],
        (Verb::Come, Target::Kind(Kind::Fox)) => &["Лисья ночь", "Рыжая банда", "Лисий набег"],
        (Verb::Come, _) => &["Серая стая", "Волчья ночь", "Серые гости"],
        (Verb::Quench, _) => &["Большая вода", "Мокрый ветер", "Конец огню"],
        (Verb::Sky, Target::Sky(Force::Bloom)) => &["Зелёная волна", "Высокая трава"],
        (Verb::Sky, Target::Sky(Force::Drought)) => &["Белое солнце", "Сухой ветер", "Пыльное лето"],
        (Verb::Sky, Target::Sky(Force::Frost)) => &["Ледяная ночь", "Северный ветер", "Мёртвый иней"],
        (Verb::Sky, _) => &["Большой дождь", "Морские тучи"],
        (Verb::Plague, _) => &["Чёрный кашель", "Гнилой туман", "Лихорадка"],
        (Verb::Burn, _) => &["Злая искра", "Огненный вал", "Красный закат"],
        (Verb::Strike, _) => &["Гнев неба", "Небесный удар", "Падающая звезда"],
        (Verb::Awaken, target) => match target.gift() {
            Gift::Plain | Gift::Ember => &["Дети пепла", "Угольная кровь"],
            Gift::Rime => &["Ледяная кровь", "Дети стужи"],
            Gift::Healer => &["Лесные целители", "Целебная кровь"],
            Gift::Bold => &["Дерзкая порода", "Храбрые сердца"],
            Gift::Venom => &["Горькая кровь", "Ядовитая шкура"],
            Gift::Fanged => &["Проснулись клыки", "Тихие клыки"],
            Gift::Ghost => &["Лесные тени", "Бесшумные"],
        },
        (Verb::Revolt, _) => &["Бунт травоядных", "Рога вперёд", "Общий сбор"],
    }
}

/// What a twisted card is called by, and which form of the twist's word goes with it: his, hers, theirs.
const fn noun(deed: &Deed) -> (&'static str, usize) {
    match (deed.verb, deed.target) {
        (Verb::Shelter, _) => ("круг", 0),
        (Verb::Heal, _) => ("отвар", 0),
        (Verb::Litter, _) => ("выводок", 0),
        (Verb::Come, _) => if deed.good { ("гости", 2) } else { ("стая", 1) },
        (Verb::Sky, Target::Sky(Force::Bloom)) => ("трава", 1),
        (Verb::Sky, Target::Sky(Force::Drought)) => ("сушь", 1),
        (Verb::Sky, Target::Sky(Force::Frost)) => ("стужа", 1),
        (Verb::Sky, _) => ("ливень", 0),
        (Verb::Quench, _) => ("туман", 0),
        (Verb::Plague, _) => ("мор", 0),
        (Verb::Burn, _) => ("огонь", 0),
        (Verb::Strike, _) => ("камень", 0),
        (Verb::Awaken, _) => ("кровь", 1),
        (Verb::Revolt, _) => ("бунт", 0),
    }
}

const fn twisted(twist: Twist) -> [&'static str; 3] {
    match twist {
        Twist::None => [""; 3],
        Twist::Mushroom => ["Грибной", "Грибная", "Грибные"],
        Twist::Healing => ["Целебный", "Целебная", "Целебные"],
        Twist::Hardening => ["Суровый", "Суровая", "Суровые"],
        Twist::Spores => ["Звёздный", "Звёздная", "Звёздные"],
        Twist::Scaring => ["Грозный", "Грозная", "Грозные"],
        Twist::Hungry => ["Голодный", "Голодная", "Голодные"],
        Twist::Darkness => ["Тёмный", "Тёмная", "Тёмные"],
        Twist::Starfall => ["Чёрный", "Чёрная", "Чёрные"],
    }
}

/// A card's name: a twisted one's is its twist's and its deed's; another's is `base` where that suits the deed, or
/// one of its own from `start` on that is not `taken`.
#[must_use]
pub fn name(deed: &Deed, base: &str, start: u64, taken: impl Fn(&str) -> bool) -> String {
    let step = ["", "", " II", " III"][usize::from(deed.strength.min(3))];
    if deed.twist != Twist::None {
        let (noun, form) = noun(deed);
        return format!("{} {noun}{step}", twisted(deed.twist)[form]);
    }
    let pool = pool(deed);
    if pool.contains(&base) {
        return format!("{base}{step}");
    }
    let from = (start % pool.len() as u64) as usize;
    let mut names = (0..pool.len()).map(|n| format!("{}{step}", pool[(from + n) % pool.len()]));
    names.find(|name| !taken(name)).unwrap_or_else(|| format!("{}{step}", pool[from]))
}

/// A name without the number of its strength.
#[must_use]
pub fn base(name: &str) -> &str {
    name.strip_suffix(" III").or_else(|| name.strip_suffix(" II")).unwrap_or(name)
}

#[must_use]
pub const fn due_name(due: Due) -> &'static str {
    match due {
        Due::Steam => "Паровой туман",
        Due::CleanCold => "Чистый холод",
        Due::StarSpores => "Звёздные споры",
        Due::Ark => "Ковчег предков",
        Due::Dawn => "Рассвет",
        Due::Winter => "Тёмная зима",
        Due::Star => "Чёрная звезда",
    }
}

/// Whether these words tell of a viewer who played such a card: «Аня: Ковчег предков».
#[must_use]
pub fn played(text: &str) -> bool {
    text.rsplit_once(": ").is_some_and(|(_, name)| Due::ALL.iter().any(|due| due_name(*due) == name))
}

#[must_use]
pub fn due_reason(due: Due, kind: Kind, gift: Gift, ends: u32) -> String {
    match due {
        Due::Steam => "Ливень встретил огонь".to_owned(),
        Due::CleanCold => "Мороз встретил мор".to_owned(),
        Due::StarSpores => "Звезда упала в живую траву".to_owned(),
        Due::Ark => "Золотой век выстоял под ударами".to_owned(),
        Due::Dawn => "Остров вернулся из ада".to_owned(),
        Due::Winter => format!("Погибших миров уже {ends}"),
        Due::Star => format!("{} заметны с неба", capital(&breed(kind, gift))),
    }
}

/// Why a card is here, from what is the matter.
#[must_use]
pub fn reason(open: &Open, good: bool) -> String {
    let (of_many, n) = (capital(open.kind.life().of_many), open.number);
    match open.why {
        Why::Edge if n == 0 => format!("{of_many} на острове больше нет"),
        Why::Edge if open.alone => format!("{of_many} осталось {n}, и пары нет"),
        Why::Edge => format!("{of_many} осталось {n}. Вид на краю"),
        Why::Blaze => format!("Остров горит: {}", blaze(n)),
        Why::Plague => format!("Болеют {}: {n} из {}", open.kind.life().many, open.of),
        Why::Want if open.dry => format!("Жажда: {n}% зверей ищут воду"),
        Why::Want => format!("Голод: {n}% зверей еле стоят"),
        Why::Golden if good => "Золотой век. Пусть хватит на всех".to_owned(),
        Why::Golden => format!("Золотой век длится уже {n} мин"),
        Why::Crowd if good => format!("{of_many} уже {n}. Пусть станут сильнее"),
        Why::Crowd => format!("{of_many} уже {n}. Им тесно"),
        Why::Tinder => "Трава по пояс, дождя нет".to_owned(),
        Why::Breed => format!("{}: их уже {n}", capital(&breed(open.kind, open.gift))),
        Why::Calm | Why::Combo | Why::Feat => quiet(good, open.severe).to_owned(),
    }
}

/// Why a card is here when nothing brought it; `loud` when elsewhere something is the matter, and it is not quiet.
const fn quiet(good: bool, loud: bool) -> &'static str {
    match (good, loud) {
        (true, false) => "На острове тихо. Самое время помочь",
        (true, true) => "Острову нужна твоя рука",
        (false, false) => "На острове слишком тихо",
        (false, true) => "Остров ещё держится",
    }
}

/// What a card does, from its own numbers.
#[must_use]
pub fn effect(deed: &Deed) -> String {
    let (many, s) = (many(deed.target), deed.seconds.round() as u32);
    let (big, n) = (capital(&many), deed.many);
    let bred = matches!(deed.target, Target::Breed(..));
    let mut said = match (deed.verb, deed.target) {
        (Verb::Shelter, Target::All) => format!("Все звери под защитой: {s} секунд охоты нет"),
        (Verb::Shelter, _) => format!("{big} под защитой: {s} секунд их не тронет ни один хищник"),
        (Verb::Heal, _) if n == u16::MAX => format!("{big}: все сыты, напоены и здоровы"),
        (Verb::Heal, _) => format!("{big}: до {n} самых слабых снова сыты и здоровы"),
        (Verb::Litter, _) => format!("{big}: детёныши прямо сейчас, выводков до {n}{}", if bred { ". Дар часто переходит детям" } else { "" }),
        (Verb::Come, _) if deed.good => format!("{big}: {n} новых выходят из тумана{}", if bred { ", и все с даром" } else { "" }),
        (Verb::Come, _) => format!("Голодные {many}, числом {n}, выходят прямо к добыче"),
        (Verb::Quench, _) if deed.strength >= 3 => "Весь огонь на острове гаснет сразу, гарь зеленеет".to_owned(),
        (Verb::Quench, _) => "Огонь в округе гаснет сразу, гарь зеленеет".to_owned(),
        (Verb::Sky, Target::Sky(Force::Bloom)) => format!("{s} секунд трава растёт вчетверо быстрее"),
        (Verb::Sky, Target::Sky(Force::Drought)) => format!("{s} секунд озёра мелеют, трава сохнет, огонь злее"),
        (Verb::Sky, Target::Sky(Force::Frost)) => format!("{s} секунд стужи: все голодают быстрее"),
        (Verb::Sky, _) => format!("{s} секунд ливня: озёра полнеют, пожары гаснут"),
        (Verb::Plague, _) => format!("{big}: заболевают сразу до {n}. Последних болезнь щадит"),
        (Verb::Burn, _) => format!("Вспыхивает сразу, мест до {n}. Дальше как повезёт"),
        (Verb::Strike, _) => format!("Удар в самое большое стадо: {many}. Воронка и огонь, но вид выживет"),
        (Verb::Awaken, target) => format!("Мутация: {many}, сразу {n}. {}. Дар переходит детям", forms(target.gift())[2]),
        (Verb::Revolt, _) => format!("{s} секунд {many} сами гонят хищников"),
    };
    said.push_str(match deed.twist {
        Twist::None => "",
        Twist::Mushroom => ". Вокруг растут грибы: травоядные сыты",
        Twist::Healing => ". Рядом бьёт живой ключ: больные встают",
        Twist::Hardening => ". Кто рядом, станет выносливее",
        Twist::Spores => ". Две минуты вокруг чаще рождаются мутанты",
        Twist::Scaring => ". Хищники рядом бегут прочь",
        Twist::Hungry => ". И все вокруг голоднее",
        Twist::Darkness => ". Все голоднее, а до пяти хищников становятся призраками",
        Twist::Starfall => ". Воронка шире обычной, и пять минут вокруг чаще рождаются мутанты",
    });
    said
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deed::{measure, price, rarity, twists, To};
    use island_core::Vec2;

    #[test]
    fn every_card_that_can_be_has_words_and_a_price() {
        let mut targets = vec![Target::All, Target::Place];
        targets.extend(Kind::ALL.map(Target::Kind));
        targets.extend([Force::Rain, Force::Bloom, Force::Drought, Force::Frost].map(Target::Sky));
        targets.extend(Kind::ALL.iter().flat_map(|kind| Gift::ALL.iter().map(|gift| Target::Breed(*kind, *gift))));
        let verbs = [Verb::Shelter, Verb::Heal, Verb::Litter, Verb::Come, Verb::Quench, Verb::Sky, Verb::Plague, Verb::Burn, Verb::Strike, Verb::Awaken, Verb::Revolt];
        let mut seen = 0;
        for verb in verbs {
            for target in &targets {
                for (good, strength) in [true, false].into_iter().flat_map(|good| (1..=3).map(move |strength| (good, strength))) {
                    let Some(does) = measure(verb, *target, good, strength) else { continue };
                    for twist in [Twist::None].into_iter().chain([Twist::Mushroom, Twist::Healing, Twist::Hardening, Twist::Spores, Twist::Scaring, Twist::Hungry, Twist::Darkness, Twist::Starfall]) {
                        let mut deed = Deed {
                            id: "deed-0".to_owned(), world: 1, good, verb, target: *target, strength, twist, many: does.many, seconds: does.seconds, reach: does.reach,
                            place: Vec2::ZERO, name: String::new(), reason: String::new(), effect: String::new(), price: 0, rarity: 0, why: Why::Edge, dry: false, to: To::Subject,
                            made_at: 0.0, expires_at: 1.0, line: 0, born_of: String::new(), by: String::new(),
                        };
                        assert!(deed.sane(), "{deed:?}");
                        for start in 0..4 {
                            deed.name = name(&deed, "", start, |_| false);
                            let letters = deed.name.chars().count();
                            assert!((1..=NAME).contains(&letters) && deed.name.split(' ').count() <= 3 && !deed.name.contains(['{', '}']), "{}", deed.name);
                            assert_eq!(name(&deed, base(&deed.name), start + 1, |_| true), if twist == Twist::None { deed.name.clone() } else { name(&deed, "", 0, |_| false) });
                        }
                        let said = effect(&deed);
                        assert!((1..=EFFECT).contains(&said.chars().count()) && !said.contains(['{', '}', '—']) && !said.contains("  "), "{said}");
                        for why in [Why::Edge, Why::Calm, Why::Crowd] {
                            let stars = price(verb, *target, good, strength, twist, why);
                            assert!((15..=500).contains(&stars) && stars.is_multiple_of(5), "{stars}");
                            assert!(rarity(why, strength, twist) <= 2);
                        }
                        seen += 1;
                    }
                    assert!(!twists(verb, *target, good).contains(&Twist::None));
                }
            }
        }
        assert!(seen > 1000, "{seen}");
    }

    #[test]
    fn no_two_sorts_of_cards_on_a_side_share_a_name() {
        let sky = |force: Force, good: bool| (Verb::Sky, Target::Sky(force), good);
        let deer = Target::Kind(Kind::Deer);
        let mut sorts = vec![
            (Verb::Shelter, deer, true), (Verb::Heal, deer, true), (Verb::Litter, deer, true), (Verb::Litter, deer, false), (Verb::Come, deer, true),
            (Verb::Come, Target::Kind(Kind::Wolf), false), (Verb::Quench, Target::Place, true), (Verb::Burn, Target::Place, false), (Verb::Plague, deer, false),
            (Verb::Strike, deer, false), (Verb::Revolt, deer, true), sky(Force::Rain, true), sky(Force::Bloom, true), sky(Force::Drought, false), sky(Force::Frost, false),
        ];
        sorts.extend(Gift::ALL.into_iter().filter(|gift| *gift != Gift::Plain).map(|gift| (Verb::Awaken, Target::Breed(Kind::Deer, gift), true)));
        let mut names: std::collections::BTreeSet<(bool, String)> = Due::ALL
            .iter()
            .flat_map(|due| [true, false].map(|good| (good, due_name(*due).to_owned())))
            .collect();
        for (verb, target, good) in sorts {
            let deed = Deed {
                id: String::new(), world: 1, good, verb, target, strength: 1, twist: Twist::None, many: 1, seconds: 1.0, reach: 1.0, place: Vec2::ZERO,
                name: String::new(), reason: String::new(), effect: String::new(), price: 0, rarity: 0, why: Why::Calm, dry: false, to: To::Subject,
                made_at: 0.0, expires_at: 1.0, line: 0, born_of: String::new(), by: String::new(),
            };
            let twisted = twists(verb, target, good).iter().map(|twist| name(&Deed { twist: *twist, ..deed.clone() }, "", 0, |_| false));
            for name in pool(&deed).iter().map(|name| (*name).to_owned()).chain(twisted) {
                assert!(names.insert((good, name.clone())), "«{name}» is the name of two sorts");
            }
        }
    }

    #[test]
    fn the_words_agree_with_their_numbers() {
        assert_eq!(breed(Kind::Deer, Gift::Ember), "угольные олени");
        assert_eq!((base("Большой выводок III"), base("Большой выводок II"), base("Рассвет")), ("Большой выводок", "Большой выводок", "Рассвет"));
        for due in Due::ALL {
            assert!(due_name(due).chars().count() <= NAME && !due_reason(due, Kind::Grouse, Gift::Venom, 3).is_empty());
        }
    }
}
