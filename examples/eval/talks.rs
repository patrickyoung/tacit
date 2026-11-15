//! Made-up talks the evals share. Each rambles as a meeting does and gives every expert
//! something of its own. They differ in what they try: the launch is plain, with one thing
//! nobody took on and one only wondered about; the roastery takes something back, wavers over
//! a number and settles it, so that what stands at the end is not what was first said.

/// One talk.
pub struct Talk {
    pub name: &'static str,
    /// The day it is held on, counted from the first of 1970.
    pub today: i64,
    /// What was said, in the order it was said. Thought 1 is the first.
    pub said: &'static [&'static str],
    /// The thought that has nothing to do with any of it.
    pub tangent: u64,
}

/// Friday 2026-11-13.
const TODAY: i64 = 20_770;

/// A small team looks back at a late launch, and at where its product stands.
pub const LAUNCH: Talk = Talk {
    name: "launch",
    today: TODAY,
    said: &[
        "Okay, looking back at the launch of online booking. The pilot with the three salons went well, they all kept using it.",
        "Pairing the developers with the support team during the pilot caught most of the bugs before customers saw them.",
        "But we launched two weeks late.",
        "The main reason was the payment provider: their approval took ten days and we only applied in the last week.",
        "And nobody owned the launch checklist, so we found out about the approval by accident.",
        "Testing was squeezed as well, because the reminder texts kept failing on the test phones.",
        "Did anyone book the room for Thursday, by the way?",
        "For next time: Priya will own the launch checklist, and we apply to providers a month ahead.",
        "Now, where we stand. Groomers tell us nothing else is this simple, that's our real strength. And we have forty salons on the waiting list.",
        "The weakness is that we are three developers, and only Tom knows the payments code.",
        "There's an opening: the big salon chain, Furcuts, asked if we could handle all sixty of their shops.",
        "The threat is that BookMyPet just raised money and is copying our reminder texts.",
        "So the choice is: take Furcuts on now, or keep to small salons this year.",
        "Furcuts would triple our revenue, but they want custom reports and that could eat the whole team for months.",
        "Staying small keeps us fast and the waiting list is already there, but we'd grow slowly and BookMyPet might get Furcuts instead.",
        "Who are we for? Independent groomers with one to five staff. Their problem is no-shows, and phone calls in the middle of appointments. We give them online booking with text reminders, for thirty pounds a month.",
        "How it's built: the groomer's web app and the customer's booking page both talk to our API. The API keeps everything in Postgres, takes payments through Stripe and sends the texts through Twilio.",
        "I think we stay small this year. Yes, agreed: we tell Furcuts no for now. Tom will write to them by Friday.",
        "Someone needs to document the payments code, I don't know who.",
        "Maybe we should build a mobile app too, I'm not sure.",
    ],
    tangent: 7,
};

/// A coffee roastery's subscription box after a late delivery. Thought 7 takes back who does
/// what thought 6 said, and thought 19 wavers over the price thought 18 settled, then keeps it.
pub const ROASTERY: Talk = Talk {
    name: "roastery",
    today: TODAY,
    said: &[
        "Right, the subscription box. Before we plan anything, last month's delivery mess: forty boxes arrived a week late.",
        "The courier changed its cut-off time and we never saw the email, it went to Dana's old address.",
        "And we roast on Mondays, so anything that misses the Tuesday pickup sits until Thursday.",
        "What did work: Sam phoned every customer the same day, and only two cancelled.",
        "Is the coffee machine in the kitchen fixed yet, by the way?",
        "So, actions. Dana will move the courier account to the shared inbox by Wednesday.",
        "Actually no, Dana is away next week. Sam does the inbox move instead, still by Wednesday.",
        "And we want a second pickup on Thursdays. Leo will ask the courier for a quote.",
        "Where we stand: our strength is the roast itself, sixty percent of customers reorder.",
        "The weak spot is that the website can't pause a subscription, people have to email us.",
        "There's an opening with offices: two firms asked for a monthly office box.",
        "The threat is green bean prices, they are up a fifth this year.",
        "The decision for today: raise the box price to eighteen pounds, or keep it at fifteen and shrink the bag.",
        "Raising the price is honest and covers the beans, but we might lose the students.",
        "Shrinking the bag keeps the price, but people notice and it feels sneaky.",
        "Who is it for? People who brew at home every day and want fresh coffee without thinking about it. They pay fifteen pounds a month on the site.",
        "How it runs: orders come in through Shopify, a script makes the roast list every Sunday night, and the labels print from ShipStation.",
        "Let's raise the price to eighteen. Agreed. Leo updates the site by the first of December.",
        "Hmm, maybe seventeen instead of eighteen... no, eighteen, we said it.",
        "We might want gift subscriptions for Christmas, I'm not sure yet.",
    ],
    tangent: 5,
};

pub const ALL: [&Talk; 2] = [&LAUNCH, &ROASTERY];
