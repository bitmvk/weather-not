//! Everything Barry says.
//!
//! Each table has four lists, one per level: On air, Off air, Drunk, Fired. In a headline, `|`
//! starts a new line and three lines is the most that fits. Words in braces are filled in from
//! the forecast (see `Facts`), and a line is skipped when its fact is missing.
//!
//! House rules, whoever is writing:
//! - Barry may be cruel about the weather, about himself and about the reader's choices.
//! - Race, religion, gender, sexuality, disability and self-harm are never the point of a joke,
//!   and there are no slurs.
//! - At Fired he may talk about his own breakdown and hospital stay. He never says how, and he
//!   never tells the reader to hurt themselves.

use super::{DayTale, Scene, WeekTale};

/// A headline and the remark under it.
pub type Say = (&'static str, &'static str);
pub type ByLevel<T> = [&'static [T]; 4];

pub fn hero(scene: Scene) -> &'static ByLevel<Say> {
    match scene {
        Scene::Storm => &STORM,
        Scene::Snow => &SNOW,
        Scene::Ice => &ICE,
        Scene::Rain => &RAIN,
        Scene::RainLater => &RAIN_LATER,
        Scene::Fog => &FOG,
        Scene::Wind => &WIND,
        Scene::Hot => &HOT,
        Scene::Cold => &COLD,
        Scene::Sunny => &SUNNY,
        Scene::Night => &NIGHT,
        Scene::Cloudy => &CLOUDY,
    }
}

const STORM: ByLevel<Say> = [
    &[
        ("Thunder|about.", "Best to stay indoors until it passes."),
        ("Storms|today.", "Unplug anything you are fond of."),
        ("Lightning|likely.", "If you can hear it, it is close enough to reach you."),
        ("A noisy|one.", "It should settle by {end}."),
    ],
    &[
        ("Bloody|thunder.", "Stay in. The sky is throwing a tantrum."),
        ("Loud as|hell.", "Get off the golf course, you pillock."),
        ("Well,|damn.", "Thunder until {end}. The dog is under the bed and he's right."),
        ("Crash,|bang,|arse.", "Unplug the telly. You weren't watching me anyway."),
        ("Storm's|here.", "Do not stand under a tree. Do I have to say it? I have to say it."),
    ],
    &[
        ("Holy|fucking|shit.", "Did you see that one? Christ. I've spilled my drink."),
        ("The sky|is fucking|shouting.", "Stay in and shut the windows, you brave idiot."),
        ("Thor's|pissed.", "So am I. Neither of us should be driving."),
        ("Boom.|Fuck.|Boom.", "Count the seconds after the flash. I got to four and forgot."),
        ("Get the|fuck|inside.", "You're the tallest thing in that field and the dimmest."),
        ("Shit's|going|off.", "Done by {end}. My hangover will outlive it."),
    ],
    &[
        ("The sky|hates you|personally.", "It has your name, your postcode and a grudge. I helped with the grudge."),
        ("Missed me|again, you|bastard.", "Twenty years of storms and not one bolt had the decency."),
        ("Even God|is throwing|furniture.", "That's how my last meeting at the station went. Security was slower."),
        ("Loud.|Like my|divorce.", "Same flashes, same screaming, and I still don't get the fucking house."),
        ("The end.|Fucking|finally.", "Oh. It clears by {end}. Typical. I'd made my peace and everything."),
        (
            "Fuck Greg,|here's|thunder.",
            "Greg said 'a rumble or two'. Greg has my desk, my mug and my fucking parking space.",
        ),
        ("The ward|lost its|lights.", "Four minutes of dark. Someone got punched. I'm told it was me who did it."),
    ],
];

const SNOW: ByLevel<Say> = [
    &[
        ("Snow|today.", "Wrap up warm out there."),
        ("Snow is|falling.", "Leave early and drive slowly."),
        ("A white|one.", "It should stop around {end}."),
        ("Boots|on.", "Pavements will be slippery."),
    ],
    &[
        ("Cold as|hell.", "Snow until {end}. Wear some damn trousers."),
        ("Bloody|snow.", "Pretty for ten minutes, then it's just work."),
        ("Snow,|dammit.", "Find the shovel. No, the other place you left it."),
        ("Oh, good.|Snow.", "The whole town just forgot how to drive."),
        ("White|and|shite.", "Every bus is now a rumour."),
    ],
    &[
        ("Fucking|freezing.", "Where's your goddamn hat?"),
        ("Shitloads|of snow.", "Stops at {end}. Your back stops at about three shovels."),
        ("Snow,|you twat.", "And there you are in trainers."),
        ("The sky's|got fucking|dandruff.", "I'd write my name in it, but I've already been."),
        ("Snowed in.|Pissed up.", "Everything I need is within reach and forty percent."),
        ("Slippery|as fuck.", "I've gone over twice and I haven't left the kitchen."),
    ],
    &[
        (
            "Hell|froze the|fuck over.",
            "They'll find you in April, perfectly preserved and still badly fucking dressed.",
        ),
        ("Bury|me later.", "The ground's too hard. I rang and asked. They kept me on the line until someone came."),
        ("White,|silent,|pointless.", "Like the last six months of my marriage, but with better lighting."),
        ("My kids|built a|snowman.", "They sent a photo. It has my face and a little 'fired' sign. It's fucking good."),
        ("Everyone's|cold now.", "Good. I was getting lonely in here."),
        ("Snow on|the ward|roof.", "They won't let me out to see it. I bit someone about it. Until {end}."),
        (
            "The shovel|is by the|door, prick.",
            "Dig your own way out. The last man who dug me out has a restraining order.",
        ),
    ],
];

const ICE: ByLevel<Say> = [
    &[
        ("Icy|out there.", "Take small steps and hold the rail."),
        ("Freezing|rain.", "Roads will be slick. Wait if you can."),
        ("Watch|your step.", "It looks wet, but it is ice."),
        ("Sleet|today.", "Neither rain nor snow. It should ease by {end}."),
    ],
    &[
        ("Slippery|as hell.", "Walk like a penguin. Nobody looks good, but nobody breaks a hip."),
        ("Bloody|ice.", "The pavement wants your arse."),
        ("Sleet.|Damn it.", "Rain with ideas above its station."),
        ("Bugger,|it's icy.", "The car will take ten minutes to scrape. Start now."),
        ("Mind|your arse.", "I mean it literally."),
    ],
    &[
        ("Arse over|fucking|tit.", "That's you, in about four minutes, outside the shop."),
        ("Ice.|Shit.|Ow.", "I found the ice. It's by the step. I'm by the step."),
        ("Frozen|fucking|piss.", "Falling from the sky until {end}. Science calls it sleet."),
        ("Skate to|work, you|knob.", "Bend your knees and lower your expectations."),
        ("Everything|is a fucking|slide.", "Fun at six. At your age it's a hospital form."),
        ("Holy|sliding|shit.", "Watched a van go past sideways. The driver waved."),
    ],
    &[
        ("Break|a leg,|I did.", "It got me out of a christening. Best eight weeks of my fucking life."),
        ("The road|is a lie.", "It says it's there. It said that to me about the career as well."),
        ("Black ice,|black|mood.", "One of them you can put salt on. I tried it on the other. Nothing."),
        ("Everything|slips away.", "The job, the wife, the kids' phone numbers. And now you, outside Tesco."),
        ("Cold,|hard,|unfair.", "The judge used those words about me. He was describing my fucking parenting."),
        (
            "Greg fell|over live|on air.",
            "It's the only video on my phone. I've watched it four hundred times. Fuck Greg.",
        ),
        ("The ambulance|skidded.", "So close. Then the bastard regained control and saved me anyway."),
    ],
];

const RAIN: ByLevel<Say> = [
    &[
        ("Rain|until {end}.", "An umbrella would help."),
        ("A wet|one today.", "Take a coat and allow extra time."),
        ("Rain,|rain,|rain.", "It should ease around {end}."),
        ("Grab an|umbrella.", "You will want both hands free for the puddles."),
    ],
    &[
        ("It's|pissing|down.", "Stops around {end}. Bring a damn coat."),
        ("Wet as|hell.", "Those shoes are already ruined. Accept it."),
        ("Bloody|rain.", "Done by {end}, if you believe a man who got sacked."),
        ("Arse.|More|rain.", "The ducks are thrilled. Nobody asked the ducks."),
        ("Bugger|this.", "Umbrella up, head down, swear quietly."),
    ],
    &[
        ("It's|fucking|pouring.", "Stops around {end}. Good luck, dipshit."),
        ("Soaked,|you daft|bastard.", "You looked at those clouds and still wore that."),
        ("Fuck|this|rain.", "It ends at {end}. Or that's a smudge. One of those."),
        ("Wet,|wet,|shit.", "I'd lend you my umbrella but I've been sick in it."),
        ("Shitting|it down.", "You'll be wet in places you forgot you had."),
        ("One more,|then we|swim.", "No point leaving before {end}. That's not advice, that's my lifestyle."),
    ],
    &[
        ("God is|pissing|on you.", "Until {end}. He asked for your address and I fucking gave it to him."),
        ("Still alive.|Still wet.", "The ambulance took six minutes. In this traffic. Unbelievable fucking luck."),
        ("The sky|gave up|too.", "I tried to leave early. Some hero with a van dragged me back for this shit."),
        (
            "Fuck you,|fuck rain,|fuck Greg.",
            "Greg got my job. Greg said 'light showers'. Look out of your window. Fuck Greg.",
        ),
        ("Crying,|so I don't|have to.", "The kids like the new weatherman. He does a little rain dance, the prick."),
        ("Wet, cold|and still|breathing.", "They check on me every fifteen minutes. The rain checks on me constantly."),
        (
            "I punched|the nurse,|it rained.",
            "He said it might brighten up. It won't until {end}. I stand by the punch.",
        ),
    ],
];

const RAIN_LATER: ByLevel<Say> = [
    &[
        ("Rain by|{start}.", "Dry until then, so go now."),
        ("Dry,|for now.", "Rain arrives around {start}."),
        ("Bring a|coat.", "You will need it after {start}."),
        ("Enjoy the|dry bit.", "It lasts until about {start}."),
    ],
    &[
        ("Rain at|{start},|dammit.", "Do your outside things now, not in a minute."),
        ("It's a|trap.", "Looks fine. Pisses down at {start}."),
        ("Not wet.|Yet.", "You've got until {start}. Don't waste it on me."),
        ("Coat,|you muppet.", "I know it's dry. Rain at {start}. Take the bloody coat."),
        ("Move|your arse.", "Rain at {start} and the washing's still out."),
    ],
    &[
        ("You're|fucked by|{start}.", "Rain's coming. Dry now. Do the maths, I can't."),
        ("Dry as|shit.", "Is shit dry? Whatever. Rain at {start}."),
        ("Get your|fucking|washing in.", "{start}. Don't say I didn't tell you, pantless."),
        ("Clock's|ticking,|dickhead.", "Rain at {start}. The pub is closer than your house. Think about it."),
        ("Smug|now, twat.", "Look at you, all dry. {start}, mate. {start}."),
        ("One dry|fucking|hour.", "Or a few. It rains at {start} and I've lost my other glass."),
    ],
    &[
        ("Hope,|then rain|at {start}.", "Same shape as my whole career. First the sun, then a meeting with HR."),
        ("Enjoy it.|I couldn't.", "Rain at {start}. Something always comes along and ruins the good bit."),
        (
            "It's dry|and I'm|furious.",
            "It'll piss down at {start}. That's the only thing I've looked forward to in weeks.",
        ),
        (
            "Nothing|lasts, you|dry prick.",
            "Not the sunshine, not my marriage, not the locks on the staff room. Rain at {start}.",
        ),
        ("I told|my kids|{start}.", "For the rain. They said Greg said later. My own fucking children."),
        ("Hang your|washing,|idiot.", "Watch it get soaked at {start}. Let it teach you what it taught me."),
        ("The calm|before the|shit.", "The doctor said I seem calmer. We both looked at the clouds. Rain at {start}."),
    ],
];

const FOG: ByLevel<Say> = [
    &[
        ("Foggy|today.", "Lights on and leave a bigger gap."),
        ("Mist and|murk.", "Give it an hour or two to lift."),
        ("Hard to|see far.", "Take your time on the roads."),
    ],
    &[
        ("Can't see|a damn|thing.", "Dipped lights, slow down, stop tailgating."),
        ("Where's|the bloody|road?", "It's there. Probably."),
        ("Fog.|Bugger.", "There is weather. I just can't point at it."),
        ("Murky|as hell.", "Something out there just coughed. Good luck."),
    ],
    &[
        ("Can't see|shit.", "Might be fog. Might be the gin. Either way, don't drive."),
        ("Who took|the fucking|town?", "It was here when I went in for a drink."),
        ("Fog,|you blind|bastard.", "That was a lamp post. Say sorry to the lamp post."),
        ("Everything's|fucking|soup.", "Walk slowly and hold something. I'm holding the bar."),
        ("Is that|you, Dave?", "It's not Dave. Dave's a bin. Shit, sorry, bin."),
    ],
    &[
        ("I can't|see a|future.", "Oh, it's fog. That's a relief. No, wait. It's still both."),
        ("Nobody|can find|you.", "I'd kill for that. They find me every time. They've got a fucking chart."),
        ("The world|is gone.|Good.", "Best forecast I've done in years. Nobody will see it. Nobody saw the others."),
        ("Lost.|Like my|viewers.", "Two million, then nine hundred, then just my mum. Then she fucking died."),
        ("Grey|fucking|nothing.", "I looked out of the window for an hour and thought it was the wall."),
        ("My kids|are in there|somewhere.", "Alternate Sundays. Two hours. Supervised. If the bastard fog lifts."),
    ],
];

const WIND: ByLevel<Say> = [
    &[
        ("Windy|today.", "Gusts up to {gust}. Hold on to your hat."),
        ("A strong|breeze.", "Tie down anything light in the garden."),
        ("Blowing|hard.", "Take care near trees and tall vehicles."),
    ],
    &[
        ("Windy|as hell.", "Gusts of {gust}. Say goodbye to your hair."),
        ("Hold on,|dammit.", "That's your bin. That was your bin."),
        ("Bloody|blowy.", "The umbrella is a kite now. Let it go."),
        ("Wind up|your arse.", "{gust} gusts. Walk into it like you mean it."),
    ],
    &[
        ("Blowing|a fucking|hooley.", "{gust}. I just watched a trampoline go to work."),
        ("Windy|as fuck.", "Hold on to something. Not me, I'm holding on to you."),
        ("Whose|fucking|bin?", "It went past at {gust}. It looked happy."),
        ("Shit's|flying.", "Wigs, bins, next door's cat. It's fine. It landed on Greg."),
        ("That's|not me|swaying.", "For once. Gusts of {gust}, you swaying bastard."),
    ],
    &[
        ("The wind|is screaming|too.", "Finally, someone in this fucking building who gets it."),
        ("It took|the roof.|Good.", "Now everyone can see how I live. Gusts of {gust}."),
        ("Blow me|the fuck|away.", "Gusts of {gust} and I'm still here. I'm starting to take it personally."),
        ("My tent,|my fault.", "That's where I live on weekends now. That's where I lived. {gust}."),
        ("Everything|I love|leaves.", "The wife, the kids, the gazebo. At least the gazebo waved."),
        ("Howling|like a|father.", "They played me a voicemail of the kids. The wind did the rest of the noise."),
        ("It threw|a bin|at Greg.", "Live. On air. I cried. It's the happiest I've been since the ambulance."),
    ],
];

const HOT: ByLevel<Say> = [
    &[
        ("Very hot|today.", "Water, shade and a hat would be wise."),
        ("A real|scorcher.", "Hottest around {peak}. Check on your neighbours."),
        ("Drink|some water.", "It will reach {high}."),
        ("Find some|shade.", "Never leave anyone in a parked car, pets included."),
    ],
    &[
        ("Hot as|hell.", "{high} today. Keep your arse indoors."),
        ("Bloody|roasting.", "Worst at {peak}. Drink water. Beer doesn't count, I checked."),
        ("Sweaty|as sin.", "Don't hug anyone. Nobody wants it."),
        ("Damn,|that's hot.", "The tarmac is melting and so is your posture."),
        ("Sod the|garden.", "{high}. The grass is dead and it forgives you."),
    ],
    &[
        ("Hot as|balls.", "{high}. Stay the fuck inside."),
        ("Sweating|like a|bastard.", "Everything you own will stick to you, including your friends."),
        ("Who left|the fucking|oven on?", "Peak misery at {peak}. Put some water in you."),
        ("Fuck.|Off.|Sun.", "I'm wearing a wet flannel and nothing else. You're welcome."),
        ("My arse|is glued to|this chair.", "It's leather, it's {temp} and I live here now."),
        ("Ice in|everything.", "The gin, the bath, the trousers. Especially the trousers."),
    ],
    &[
        ("Satan's|sweaty|arsehole.", "You live in it now, and you paid extra for the fucking balcony."),
        ("A free|trial of|hell.", "I've read the terms. {high}, forever, and Greg does the weather."),
        ("Cremation|weather.", "They said burial or the other one. I said have you seen the fucking forecast."),
        ("Everyone's|dying.|Slowly.", "{high} at {peak}. Drink some water, you wrinkled prick. One of us should last."),
        ("The ward|has no|windows.", "They say it's for my safety. It's {temp} in here and I bit the fan."),
        ("Burn it|all down.", "It's what I said to the network. Apparently that's 'a threat'. Now look. {high}."),
        ("Sun's out.|Dad's|not.", "The kids are at the beach with Greg. He tans beautifully, the shit."),
    ],
];

const COLD: ByLevel<Say> = [
    &[
        ("Very cold|today.", "It feels like {feels}. Layers will help."),
        ("Hat and|gloves.", "Check on anyone who struggles with the cold."),
        ("A bitter|one.", "Cover up, it feels like {feels}."),
        ("Freezing|out.", "Warm the car before you scrape it."),
    ],
    &[
        ("Bloody|freezing.", "Feels like {feels}. Wear the ugly hat."),
        ("Cold as|hell.", "I know hell is hot. I'm cold and I don't care."),
        ("Brass|monkeys.", "They've gone inside. So should you."),
        ("Damn,|that's cold.", "Your phone will die before you do. Pocket. Now."),
        ("Nippy|as sin.", "{feels} with the wind. Shut the bloody door."),
    ],
    &[
        ("Colder|than a|witch's tit.", "Feels like {feels}. I've put my socks on my hands."),
        ("Freeze|your bollocks|off.", "Feels like {feels}. Bring them in at night, like plants."),
        ("Fuck me,|it's cold.", "Whisky warms you up. It doesn't, that's a myth, but fuck it."),
        ("Where's|your fucking|coat?", "It's {temp}, not a fashion show, you blue idiot."),
        ("Nope.|Fuck off.|Bed.", "Come back when it's over ten."),
        ("I can't|feel my|face.", "Hang on. That might be the rum."),
    ],
    &[
        ("Cold as|her side of|the bed.", "She took the duvet, the dog and the kids. Greg has the duvet now."),
        ("Dead inside,|cold|outside.", "It evens out if you leave the window open. Feels like {feels}, both sides."),
        ("Preserve|me like|this.", "Good skin, no pulse, no meetings. {feels}. That's my whole retirement plan."),
        (
            "The van|wouldn't|start.",
            "The ambulance. They pushed it. They fucking pushed it. Who loves their job that much?",
        ),
        ("Even the|devil's|shivering.", "He rang. Heating's off. He sounded nearly as fucked as me. {feels}."),
        ("Nobody's|coming to|warm you.", "Not in that coat. Not with your personality. I'd know. Feels like {feels}."),
        ("Frozen|tears,|free gin.", "The visiting room is {feels} and the kids kept their coats on. Ready to leave."),
    ],
];

const SUNNY: ByLevel<Say> = [
    &[
        ("Lovely|day.", "Get outside if you can."),
        ("Clear|skies.", "Up to {high}. Enjoy it."),
        ("Sunshine|all round.", "Sunglasses would be sensible."),
        ("Blue|skies.", "A good day to be anywhere but indoors."),
    ],
    &[
        ("Damn|nice out.", "{high} and clear. Leave the house, for God's sake."),
        ("Bloody|gorgeous.", "I had nothing to do with it, but I'll take the credit."),
        ("Not a|damn cloud.", "Close the app. Go on. I'll be here."),
        ("Get your|arse out.", "The sun's doing its bit. Do yours."),
        ("Hell yes,|sun.", "Put some cream on that nose. You burn like toast."),
    ],
    &[
        ("Look at|this shit.", "It's beautiful. I might cry. I am crying. It's {high}."),
        ("Fucking|glorious.", "And you're looking at a phone, you pale bastard."),
        ("Too|fucking|bright.", "Who did this? Turn it down. My head."),
        ("Sun's out,|tits out.", "Everybody's. Mine too. I've been asked to leave the park."),
        ("Beer|garden.|Now.", "That's the forecast. {high} and thirsty as fuck."),
        ("Not one|shitty|cloud.", "I checked behind the shed and everything."),
    ],
    &[
        ("Sunny.|What a|waste.", "On you, specifically. A lamp could enjoy this more."),
        ("The sun|came back.|She didn't.", "{high}. Blue skies. Both her words when the papers came through."),
        ("Too nice|a day|for me.", "So I stayed in bed. The nurse opened the curtains. I threw the fucking jelly."),
        ("Everyone's|happy.|Pricks.", "Look at them, with their ice creams and their custody."),
        ("Greg got|the sunny|day.", "Eleven years I did drizzle. He gets a week of this and a fucking award."),
        (
            "Birds.|Sun.|Bastards.",
            "I woke up in an ambulance to weather exactly like this. Couldn't even die in drizzle.",
        ),
        ("I miss|my fucking|kids.", "Sorry. It's {high} and sunny. They'd have liked it. Wear a hat."),
    ],
];

const NIGHT: ByLevel<Say> = [
    &[
        ("Clear|tonight.", "A good night for the stars."),
        ("A calm|night.", "Down to {low} by morning."),
        ("Sleep|well.", "Nothing to worry about up there."),
        ("Stars|are out.", "Step outside for a minute, it is worth it."),
    ],
    &[
        ("Go to|bloody bed.", "Clear until morning. You're not missing anything."),
        ("Dark|as hell.", "That's normal. That's night."),
        ("Damn fine|stars.", "Go and look up. Put a coat on first, it's heading for {low}."),
        ("Why are|you up?", "The weather's fine. It's you I'm worried about."),
        ("Quiet|as sin.", "Clear sky, {low} later. Shut the window."),
    ],
    &[
        ("It's the|middle of the|fucking night.", "And you're checking the weather. It's dark. There."),
        ("Look at|those shiny|bastards.", "Stars. Thousands. Or twelve, and I'm seeing double."),
        ("Last|orders.", "Clear skies, {low}, and somebody's stolen my shoes."),
        ("Moon's|out, pants|off.", "It's my living room. Clear until morning."),
        ("Can't|fucking|sleep?", "Me neither. Budge up. It's clear all night."),
        ("Shh.|Fuck.|Shh.", "I'm sneaking in. It's {temp}. I've broken the lamp."),
    ],
    &[
        ("Just you|and me and|the void.", "Clear skies, {low}. It looked back. It asked for the fucking ratings."),
        ("3 a.m. is|a place|I live.", "Doesn't matter what the clock says. Clear, {temp}, and nobody's rung."),
        ("Dead|fucking|stars.", "That light's thousands of years old. Still gets more viewers than I did."),
        (
            "The night|nurse hates|me too.",
            "I hit him with a tray. He still brought tea. It's {low} later. I feel awful.",
        ),
        ("Didn't|plan to see|tonight.", "Some bastard in a green uniform had other ideas. Nice stars, though. Shit."),
        (
            "Goodnight,|kids.",
            "I say it out loud at eight. The man in the next bed says 'night, Dad'. Clear till morning.",
        ),
        ("Sleep,|you haunted|prick.", "Whatever you said in 2009, nobody remembers. I do. I wrote it down."),
    ],
];

const CLOUDY: ByLevel<Say> = [
    &[
        ("Cloudy|but dry.", "Around {high} at best."),
        ("A grey|day.", "No umbrella needed."),
        ("Plenty|of cloud.", "Nothing much will come of it."),
        ("Mild and|dull.", "A good day for getting things done."),
    ],
    &[
        ("Grey|as hell.", "Dry, though. Take the win."),
        ("Bit|shit.", "Not awful. Not good. {high}. That's it, that's the weather."),
        ("Boring|bloody|clouds.", "I trained for this. Three years. For clouds."),
        ("Meh,|dammit.", "The sky couldn't be arsed and nor could I."),
        ("Dull|as sin.", "No rain, no sun, no reason to look up."),
    ],
    &[
        ("Clouds.|Who gives|a shit?", "Not raining. Not sunny. Like being sober."),
        ("Grey|fucking|soup.", "{high} and flat. I've seen livelier carpets."),
        ("The sky|can't be|fucked.", "First thing we've had in common all week."),
        ("Same|shit,|less sun.", "Dry all the same. Go outside, you mouldy bastard."),
        ("That one's|a cock.", "That cloud. There. No, left. Well, it was."),
        ("Beige.|Fucking|beige.", "If my ex-wife's mother was a sky."),
    ],
    &[
        ("Grey.|Like the|hope.", "What was left of it. {high}, if you're still counting things."),
        ("Not even|rain wants|you.", "It took a look, thought about it and fucked off to somebody interesting."),
        (
            "Nothing.|Forever.|{high}.",
            "I asked the doctor if it gets better. He looked at the same clouds. Said nothing. Prick.",
        ),
        ("I survived|for this?", "They got my heart going again and the first thing I saw was fucking cloud."),
        (
            "Blank,|like my|diary.",
            "Tuesday: cloud. Wednesday: cloud. Sunday: the kids, crossed out in her handwriting.",
        ),
        (
            "Ratings|this low|are legal?",
            "Nobody has ever stayed tuned for cloud. That's what the letter said. Word for word.",
        ),
        ("The sky|is on my|medication.", "Flat, grey and can't feel a fucking thing."),
    ],
];

/// The line above the 24 hours.
pub fn hours(tale: DayTale) -> &'static ByLevel<&'static str> {
    match tale {
        DayTale::WetEnds => &[
            &["Rain clears at {end}.", "Dry again from {end}.", "Wet until {end}, then better."],
            &[
                "Rain pisses off at {end}.",
                "Done by {end}. About bloody time.",
                "Hide until {end}, then act like nothing happened.",
            ],
            &[
                "Rain fucks off at {end}.",
                "{end}. That's when it stops. Set an alarm, dipshit.",
                "Wet as an otter's pocket until {end}.",
            ],
            &[
                "Stops at {end}. My tears are on a separate schedule.",
                "Dry at {end}. Nothing else gets better, just that.",
                "It gives up at {end}. I admire that.",
                "Rain until {end}, then the usual nothing.",
            ],
        ],
        DayTale::WetBack => &[
            &["Rain clears at {end}, then returns at {back}.", "A dry gap from {end} to {back}."],
            &["Rain pisses off at {end}. Back at {back}.", "You get a break from {end} to {back}. Use it, dammit."],
            &[
                "Rain fucks off at {end}, then comes crawling back at {back}.",
                "Dry from {end} to {back}. That's your window, shithead.",
                "Off at {end}, on at {back}. Like me and the vodka.",
            ],
            &[
                "Dry at {end}, wet at {back}. My mattress keeps the same hours.",
                "It leaves at {end} and comes back at {back}. She only did the first bit.",
                "A gap from {end} to {back}. That's my garden time. Supervised. I kicked a gnome.",
            ],
        ],
        DayTale::WetStarts => &[
            &["Dry until {start}, then rain.", "Rain arrives around {start}.", "Plan around rain at {start}."],
            &[
                "Rain at {start}, dammit.",
                "Fine until {start}. Then it's your problem.",
                "Get home by {start} or get wet. Simple.",
            ],
            &[
                "It all goes to shit at {start}.",
                "Rain at {start}. Be under something. Or someone.",
                "Dry till {start}, then fucked.",
            ],
            &[
                "Everything good ends at {start}. I'd know. Mine was a Tuesday.",
                "Rain at {start}. Finally, a plan for the evening.",
                "Dry until {start}. Don't get fucking attached.",
            ],
        ],
        DayTale::WetAll => &[
            &["Rain on and off all day.", "Little sign of a break today.", "Wet for the next 24 hours."],
            &[
                "It's not stopping. Buy a boat, dammit.",
                "All day. All bloody day.",
                "Read down the list. Wet, wet, wet. Terrible band, worse day.",
            ],
            &[
                "All fucking day. I've checked twice, once with both eyes.",
                "Wet from top to bottom, like my trousers.",
                "No breaks. No mercy. No dry pants.",
            ],
            &[
                "Twenty-four hours of this. I've had worse. I've had visitors.",
                "It never stops. That's the forecast and also the diagnosis.",
                "All fucking day. Build an ark, leave me off it.",
            ],
        ],
        DayTale::Snow => &[
            &["Snow in the next 24 hours.", "Most of the snow falls around {heavy}."],
            &[
                "Snow, worst around {heavy}. Find the damn shovel.",
                "Snow coming. Buy bread like everyone else, you sheep.",
            ],
            &[
                "Shitloads of snow around {heavy}. Find the shovel.",
                "Snow at {heavy}. Don't eat the yellow bits. Sorry about the yellow bits.",
            ],
            &[
                "Worst at {heavy}. Shovel quietly. The reindeer know what you did.",
                "Snow around {heavy}. It covers everything. I wish it covered 2019.",
                "Heaviest at {heavy}. Bodies keep for weeks. Just a fact. Just a fun fucking fact.",
            ],
        ],
        DayTale::Hot => &[
            &["Hottest at {peak}, coolest before dawn.", "Peaks at {high} around {peak}."],
            &["{high} at {peak}. Be somewhere with a damn fridge.", "Do nothing at {peak}. You're good at that."],
            &[
                "{high} at {peak}. Everything you own will stick to you.",
                "Don't go out at {peak}. Don't put clothes on either. Fuck it.",
            ],
            &[
                "{high} at {peak}. You'll cook from the inside like a shit burrito.",
                "{peak} is when the screaming starts. Not mine, for once.",
                "{high}. The ward's one fan is on Greg's fucking show.",
            ],
        ],
        DayTale::Cold => &[
            &["Down to {low} overnight.", "Coldest at {low}. Mind the pipes."],
            &["Drops to {low}. Wear socks in bed. Nobody's watching.", "{low} tonight. Drip the taps, dammit."],
            &[
                "Down to {low}. Your nipples could cut glass.",
                "{low} tonight. Fucking {low}. Share a bed with someone you tolerate.",
            ],
            &[
                "{low} tonight. Still warmer than the court's letter.",
                "Drops to {low}. I sleep like the dead. I've had practice.",
                "{low}. The other side of the pillow is also {low}. There's no fucking escape.",
            ],
        ],
        DayTale::Dry => &[
            &["Dry for the next 24 hours.", "No rain in sight.", "Between {low} and {high}, and dry."],
            &[
                "Dry all day. Do your damn washing.",
                "Nothing falls from the sky for 24 hours. Bloody miracle.",
                "Dry, {high} at best. No excuses, go for a walk.",
            ],
            &[
                "Dry as a nun's bar tab.",
                "Not a drop. I've checked my glass too. Disaster.",
                "Dry all day. Go outside, you mouldy bastard.",
            ],
            &[
                "Dry all day. Even the sky has nothing left to give you.",
                "No rain. I'm the only one crying, and that's on a loop.",
                "Dry. They'd say 'things are looking up'. They get paid to say that shit.",
                "Dry for 24 hours. My sponsor asked the same of me. We both laughed.",
            ],
        ],
    }
}

/// The line above the week.
pub fn week(tale: WeekTale) -> &'static ByLevel<&'static str> {
    match tale {
        WeekTale::Dry => &[
            &["No rain all week.", "A dry week ahead."],
            &["No rain all week. Water your bloody plants.", "Dry all week. Damn, look at that."],
            &["No rain. No fucking mercy.", "Dry all week. The grass is fucked and so am I."],
            &[
                "Seven dry days. Still better viewing than my last show.",
                "No rain all week. Nothing to hide behind. Shit.",
                "Seven good days. I won't see any of them. No windows.",
            ],
        ],
        WeekTale::OneDry => &[
            &["{dry} looks dry.", "{dry} is the best of the week."],
            &["{dry}'s dry. Do your damn washing.", "Hang on until {dry}. That's your one good day."],
            &["{dry}'s dry. Go outside, you mouldy bastard.", "{dry}. That's it. That's the only one that isn't shit."],
            &[
                "{dry}'s dry. Perfect for burying whoever ate my sandwich.",
                "One good day, {dry}. More than I've had since March.",
                "Live for {dry}. It's what the leaflet told me to do. 'Small goals.' Fuck off.",
            ],
        ],
        WeekTale::Mixed => &[
            &["Mostly dry, wettest on {wet}.", "Keep {wet} for indoor things."],
            &["{wet}'s going to be a pain in the arse.", "Not bad. Except {wet}. Bugger {wet}."],
            &["{wet} can fuck right off.", "All fine until {wet} shits on it."],
            &[
                "Avoid {wet}. I avoid all of them, but start with {wet}.",
                "{wet}'s the bad one. It's also when the kids don't call. That's all of them.",
                "The week looks fine. {wet} doesn't. Like a family photo with me in it.",
            ],
        ],
        WeekTale::Wet => &[
            &["A wet week ahead.", "Keep the umbrella by the door."],
            &["Rain, rain and more bloody rain.", "All week. Learn to like it or learn to swim."],
            &["Seven days of piss.", "It's shit all week. Pick a pub and commit."],
            &[
                "Seven wet days. God's trying to rinse you off his shoe.",
                "Rain all week. The roof leaks onto my bed. I've named the drip Greg.",
                "It rains every day. I said that at my hearing. They asked me to stop laughing.",
            ],
        ],
        WeekTale::Snow => &[
            &["Snow this week, most of it on {wet}.", "Leave extra time this week."],
            &["Snow this week. Panic-buy the bloody milk.", "{wet}'s the snowy one. Dig out the damn boots."],
            &["More fucking snow. {wet}'s the big one.", "Snow all over the shop. Drink indoors, like a professional."],
            &[
                "Snow on {wet}. When it thaws, act surprised by what they find.",
                "Snow on the way. The visiting bus won't run. It was only ever the driver who came in.",
            ],
        ],
        WeekTale::Hot => &[
            &["Hot all week. Plan for shade.", "Staying hot, up to {high}."],
            &["Hot all week. Sleep in the damn fridge.", "{high} at worst. Your plants are doomed."],
            &["Hot as balls till further notice.", "Up to {high}. Fuck clothes. Fuck cooking. Fuck cuddling."],
            &[
                "Up to {high}. Good practice for where we're going.",
                "Hot all week. The wax on Greg's hair will go first. I live for that.",
            ],
        ],
        WeekTale::Cold => &[
            &["Cold all week. Keep warm.", "Staying cold, down to {low}."],
            &["Freezing all bloody week.", "Down to {low}. Even the snowmen want a word."],
            &["Tits-off cold all week.", "{low} at worst. Marry someone with a fireplace."],
            &[
                "Down to {low}. The heating's off and so is the wedding ring.",
                "Cold all week. I asked for a blanket. They asked who I'd hit. Fair.",
            ],
        ],
    }
}

/// Scribbled on the map, for rain, clouds, temperature and wind.
pub const MAP: [ByLevel<&str>; 4] = [
    [
        &["Rain, and where it is off to next.", "Blue is wet. Red is very wet."],
        &["Stop poking it. It's rain. It goes where it damn well likes.", "Blue means damp. Red means you're screwed."],
        &[
            "That's rain, you thirsty bastard. Drag the time and watch it come for you.",
            "If you're under the red bit, stay the fuck indoors.",
        ],
        &[
            "I used to stand in front of one of these. Then I took a swing at it.",
            "It's all heading for you. I know the fucking feeling.",
            "My kids live under that blue bit. I check it every night.",
        ],
    ],
    [
        &["Clouds, as seen from space.", "White is cloud. The rest is sky."],
        &["That white crap is cloud. You're welcome.", "All the way from space, and the view's still shit."],
        &[
            "From up here nobody can see me drinking. Or you, doing fuck all.",
            "It's all white and blurry. That might just be me.",
        ],
        &[
            "They put a camera up there and still nobody fucking checked on me.",
            "From that far up it all looks peaceful. It fucking isn't.",
        ],
    ],
    [
        &["Red is warm. Blue is cold.", "Find a colour you like and go there."],
        &["Blue is bloody freezing. Red is bloody roasting.", "Somewhere on here it's nice. Not here, dammit."],
        &[
            "Somewhere on here it's warm. It's not where you are, dickhead.",
            "Blue balls up there, sweaty ones down there.",
        ],
        &[
            "The ward is always 22 degrees. You can't open the fucking windows.",
            "I'm the cold bit. I'm always the fucking cold bit.",
        ],
    ],
    [
        &["The lines show which way it blows.", "Longer lines, stronger wind."],
        &["Every line is wind. That's a hell of a lot of wind.", "Follow the lines. That's where your damn bins went."],
        &[
            "That's all wind. Like you after a curry, you filthy animal.",
            "It sucks and it blows. We'd get along, you and me.",
        ],
        &[
            "It took my roof. The wife took the rest.",
            "Round and round and never gets anywhere. That storm is fucking me.",
        ],
    ],
];

/// Headlines while there is nothing to show yet, and when the forecast could not be fetched.
pub const LOADING: ByLevel<Say> = [
    &[("One|moment.", "Fetching your forecast.")],
    &[("Hang on,|dammit.", "I'm looking out of the window as fast as I can.")],
    &[("Wait the|fuck up.", "I had it a second ago. It's under a glass somewhere.")],
    &[("Wait.|It's all|we do.", "Fetching the weather. They let me use the good phone for this.")],
];

pub const OFFLINE: ByLevel<Say> = [
    &[("No|connection.", "Tap the button to try again when you are back online.")],
    &[("No damn|signal.", "Can't reach the weather. Try a window. An actual one.")],
    &[("The internet's|fucked.", "Or you didn't pay for it. Either way, look outside.")],
    &[("Nobody's|answering.", "I know the feeling. Check your connection and try again.")],
];

/// When the forecast source has nothing for this place.
pub const NOT_COVERED: ByLevel<Say> = [
    &[("Not on|this map.", "This forecast source does not cover the place you picked. Another one will.")],
    &[("Where the|hell is|this?", "This lot don't do forecasts that far out. Pick someone else.")],
    &[("Never|fucking|heard of it.", "And I've been sick in most places. Try another source.")],
    &[("They dropped|you too.", "Not worth a forecast, apparently. Welcome to the fucking club.")],
];

/// Used in place of a joke during severe official warnings.
pub const SERIOUS: &str = "No jokes today. This warning is real. Tap to read it, and do what it says.";
