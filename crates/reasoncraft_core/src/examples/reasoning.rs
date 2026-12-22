//! The reasoning example: should cities make public transport free?
//!
//! Three reasons and two objections under the claim. The first reason has
//! a co-premise, an objection to one premise and an objection to the
//! whole card; the first objection is rebutted. Every premise rests on a
//! source, and everything is rated. Every reason and objection keeps the key
//! words of the statement it is about, so the Check tab finds nothing here.

use super::{Lang, card, rate, source, start};
use crate::edit::EditError;
use crate::ids::Parent;
use crate::model::Acceptance::{Accept, Unsure};
use crate::model::CardKind::{Objection, Reason};
use crate::model::CardStrength::{Strong, Weak};
use crate::model::SourceRating::{Shaky, Solid};
use crate::model::{BoxKind, Document, SourceType};

pub(super) fn build(l: Lang) -> Result<Document, EditError> {
    let mut d = start(
        l,
        l.s(
            "Cities should make public transport free",
            "Steden moeten het openbaar vervoer gratis maken",
        ),
        l.s(
            "Example: free public transport",
            "Voorbeeld: gratis openbaar vervoer",
        ),
    )?;
    let claim = Parent::Box(d.root);
    d.add_box(
        claim,
        BoxKind::Note,
        l.s(
            "Free here means that nobody pays a fare for buses, trams or trains within the city.",
            "Gratis betekent hier dat niemand betaalt voor bussen, trams of treinen binnen de stad.",
        ),
    )?;
    fewer_cars(&mut d, l)?;
    low_incomes(&mut d, l)?;
    already_done(&mut d, l)?;
    lost_income(&mut d, l)?;
    better_service(&mut d, l)?;
    d.set_acceptance(d.root, Some(Accept))?;
    Ok(d)
}

/// The first reason: fewer cars. A co-premise, an objection to its first
/// premise and an objection to the whole card.
fn fewer_cars(d: &mut Document, l: Lang) -> Result<(), EditError> {
    let (card_id, p) = card(
        d,
        Parent::Box(d.root),
        Reason,
        &[
            l.s(
                "Free public transport would replace many car trips",
                "Gratis openbaar vervoer zou veel autoritten vervangen",
            ),
            l.s(
                "Cities should make cutting car traffic a priority",
                "Steden moeten werk maken van minder autoverkeer",
            ),
        ],
    )?;
    rate(d, card_id, Strong, &p, &[Unsure, Accept])?;
    source(
        d,
        p[0],
        SourceType::Publication,
        l.s(
            "Studies of fare-free schemes report more passengers once fares were dropped",
            "Onderzoek naar gratis vervoer laat meer gebruik zien zodra reizigers niet meer hoeven te betalen",
        ),
        Shaky,
    )?;
    source(
        d,
        p[1],
        SourceType::ExpertOpinion,
        l.s(
            "Health agencies name road traffic as a main source of air pollution in cities",
            "Volgens gezondheidsdiensten is wegverkeer een belangrijke bron van luchtvervuiling in steden",
        ),
        Solid,
    )?;
    let (walkers, q) = card(
        d,
        Parent::Box(p[0]),
        Objection,
        &[l.s(
            "Free public transport would replace walks more often than car trips",
            "Gratis openbaar vervoer zou vaker wandelingen vervangen dan autoritten",
        )],
    )?;
    rate(d, walkers, Weak, &q, &[Accept])?;
    source(
        d,
        q[0],
        SourceType::Publication,
        l.s(
            "A study of free public transport in Tallinn found that walking fell as bus use rose",
            "Een studie naar het gratis openbaar vervoer in Tallinn vond dat er minder werd gelopen toen het busgebruik steeg",
        ),
        Solid,
    )?;
    let (charge, z) = card(
        d,
        Parent::Card(card_id),
        Objection,
        &[l.s(
            "A congestion charge could cut car traffic while raising money instead of costing it",
            "Een spitsheffing kan autoverkeer terugdringen terwijl ze geld oplevert in plaats van geld kost",
        )],
    )?;
    rate(d, charge, Weak, &z, &[Accept])?;
    source(
        d,
        z[0],
        SourceType::Example,
        l.s(
            "Stockholm's congestion charge cut traffic into the city centre by about a fifth",
            "De spitsheffing in Stockholm verminderde het verkeer naar het centrum met ongeveer een vijfde",
        ),
        Solid,
    )?;
    Ok(())
}

/// The second reason: people on low incomes. Two premises.
fn low_incomes(d: &mut Document, l: Lang) -> Result<(), EditError> {
    let (card_id, p) = card(
        d,
        Parent::Box(d.root),
        Reason,
        &[
            l.s(
                "Free public transport would help people on low incomes get to work",
                "Gratis openbaar vervoer zou mensen met een laag inkomen helpen om op hun werk te komen",
            ),
            l.s(
                "Cities should make sure that everyone can afford to get around",
                "Steden moeten het voor iedereen betaalbaar maken om zich te verplaatsen",
            ),
        ],
    )?;
    rate(d, card_id, Strong, &p, &[Accept, Accept])?;
    source(
        d,
        p[0],
        SourceType::ByDefinition,
        l.s(
            "A fare takes a larger share of a small budget than of a large one",
            "Een kaartje kost een groter deel van een klein budget dan van een groot budget",
        ),
        Solid,
    )?;
    source(
        d,
        p[1],
        SourceType::MyBasis,
        l.s(
            "People who cannot travel miss out on work, school and care",
            "Wie niet kan reizen, mist kansen op werk, school en zorg",
        ),
        Solid,
    )?;
    Ok(())
}

/// The third reason: it is done already. One premise, two sources.
fn already_done(d: &mut Document, l: Lang) -> Result<(), EditError> {
    let (card_id, p) = card(
        d,
        Parent::Box(d.root),
        Reason,
        &[l.s(
            "Some cities already make public transport free",
            "Sommige steden maken het openbaar vervoer al gratis",
        )],
    )?;
    rate(d, card_id, Weak, &p, &[Accept])?;
    source(
        d,
        p[0],
        SourceType::Example,
        l.s(
            "Tallinn has offered free public transport to its residents since 2013",
            "Tallinn biedt zijn inwoners sinds 2013 gratis openbaar vervoer",
        ),
        Solid,
    )?;
    source(
        d,
        p[0],
        SourceType::Event,
        l.s(
            "Luxembourg, including its capital, made all public transport in the country free in 2020",
            "Luxemburg, met inbegrip van de hoofdstad, maakte in 2020 al het openbaar vervoer in het land gratis",
        ),
        Solid,
    )?;
    Ok(())
}

/// The first objection: lost fare income, rebutted.
fn lost_income(d: &mut Document, l: Lang) -> Result<(), EditError> {
    let (card_id, p) = card(
        d,
        Parent::Box(d.root),
        Objection,
        &[l.s(
            "Cities that make public transport free lose the income from fares",
            "Steden die het openbaar vervoer gratis maken, verliezen de inkomsten uit kaartjes",
        )],
    )?;
    rate(d, card_id, Weak, &p, &[Unsure])?;
    source(
        d,
        p[0],
        SourceType::Data,
        l.s(
            "Transport budgets list ticket sales as a source of income",
            "Begrotingen van vervoersbedrijven noemen kaartverkoop als bron van inkomsten",
        ),
        Solid,
    )?;
    let (rebuttal, r) = card(
        d,
        Parent::Box(p[0]),
        Objection,
        &[l.s(
            "Some cities that make public transport free lose little income, because fares paid only a small part of the costs",
            "Sommige steden die het openbaar vervoer gratis maken, verliezen weinig inkomsten, omdat kaartjes maar een klein deel van de kosten dekten",
        )],
    )?;
    rate(d, rebuttal, Weak, &r, &[Accept])?;
    source(
        d,
        r[0],
        SourceType::Media,
        l.s(
            "News reports on Luxembourg's switch said fares had covered less than a tenth of the costs",
            "Volgens nieuwsberichten over de overstap in Luxemburg dekten de kaartjes minder dan een tiende van de kosten",
        ),
        Solid,
    )?;
    Ok(())
}

/// The second objection: the money could buy better service.
fn better_service(d: &mut Document, l: Lang) -> Result<(), EditError> {
    let (card_id, p) = card(
        d,
        Parent::Box(d.root),
        Objection,
        &[l.s(
            "Cities that make public transport free have less money left for more frequent services",
            "Steden die het openbaar vervoer gratis maken, houden minder geld over om het vaker te laten rijden",
        )],
    )?;
    rate(d, card_id, Weak, &p, &[Unsure])?;
    source(
        d,
        p[0],
        SourceType::ExpertOpinion,
        l.s(
            "Many transport planners say that frequent, reliable service wins more riders than low fares",
            "Veel vervoersplanners zeggen dat een hoge frequentie en een betrouwbare dienstregeling meer reizigers trekken dan lage prijzen",
        ),
        Solid,
    )?;
    Ok(())
}
