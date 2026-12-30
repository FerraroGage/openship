'use strict';
// Everything that can be said, for people. The test in words.rs reads this list: each line has to be understood as what
// stands at its end, and no command may be missing here. So GUIDE stays plain JSON.
// A line: what to say, what it does, other ways to say it, and what words.rs makes of it.
const GUIDE = [
  ["While packing", [
    ["Print labels", "Prints the labels for the whole group.", ["Print label", "Print the labels", "Print the label", "Print these labels", "Print this label", "Print my labels", "Print all labels", "Print it", "Print them", "Print that", "Print this", "Print this one", "Print out the labels", "Print out the label", "Print the shipping labels", "Print the shipping label", "Print shipping labels", "Print shipping label", "Print my label", "Print all the labels", "Print all of them", "Print them all", "Print them out", "Print it out", "Print those", "Print these", "Print those labels", "Print that label"], "Do(Print)"],
    ["Next", "Marks this one as packed and goes to the next.", ["Next one", "Next order", "Next group", "Next box", "Packed", "All packed", "It's packed", "Done", "All done", "That's done", "Ready for the next one", "Next up", "Go next", "Go to next", "Go to the next one", "Go to the next", "On to the next one", "On to the next", "Move on", "Moving on", "Move on to the next one", "Move to the next one", "Finished", "I'm finished", "I'm done", "This one's done", "This one is done", "That one's done", "This one is packed", "That one is packed", "That's packed", "Packed it", "I packed it", "Packed that one", "Boxed up", "All boxed up", "It's boxed up", "Taped up", "Ready for the next"], "Do(Next)"],
    ["Skip this one", "Leaves it for the end of the list.", ["Skip", "Skip it", "Skip this", "Skip that", "Skip that one", "Skip this order", "Skip this group", "Pass", "Pass on this one", "Skip ahead", "Skip to the next one", "Skip over it", "Skip over this one", "Leave this one", "Leave this one for later", "Save it for later", "Save this one for later", "Do it later", "Do this one later", "I'll do it later", "I'll do this one later", "Come back to it later", "Come back to this one later", "Come back to this one", "Set it aside", "Set this one aside", "Put it aside"], "Do(Skip)"],
    ["Go back", "Goes to the one before.", ["Back", "Back up", "Go back one", "Previous", "Previous one", "Last one again", "Back one", "One back", "Go back to the last one", "Go to the last one", "Go to the previous one", "Last one", "The last one", "The one before", "The previous one", "Go backwards", "Take me back", "Previous order", "Previous group", "Undo", "Undo that"], "Do(Back)"],
    ["Say that again", "Reads it out once more.", ["Repeat", "Repeat that", "Say it again", "Say again", "Again", "One more time", "What was that", "What did you say", "Read it again", "Pardon", "Repeat it", "Repeat this", "Repeat that one", "Come again", "Read that again", "Read it one more time", "Read it out again", "Tell me again", "What was it", "What did you just say", "Say what", "I didn't hear that", "I didn't hear you", "I didn't catch that", "Didn't catch that", "I missed that", "Say that one more time", "Say it one more time", "Sorry, what was that"], "Do(Repeat)"],
    ["Pause", "Stops until you're back.", ["Pause it", "Pause packing", "Pause that", "Pause for a second", "Pause for a minute", "Hold on", "Hold on a second", "Hold on a minute", "Hold up", "Hang on", "Hang on a second", "Hang on a minute", "Wait", "Wait up", "Wait a second", "Wait a minute", "Wait a moment", "One second", "One minute", "One moment", "Just a second", "Just a minute", "Just a moment", "Give me a second", "Give me a minute", "Give me a moment", "Stop", "Stop for now", "Stop for a second", "Stop for a minute", "Stop packing", "Take a break", "I need a break", "Time for a break", "Break time", "Lunch break", "Be right back", "I'll be right back", "I have to go", "Pause this", "Pause here", "Pause the packing", "Pause for a moment", "Pause a second", "Pause a minute", "Put it on pause", "Take a pause", "Freeze", "Hold", "Hold it", "Hold it right there", "Hold that thought", "Hold on one second", "Hold on one minute", "Hold on a moment", "Hang on one second", "Hang on a moment", "Hang tight", "Sit tight", "Stand by", "Time out", "One sec", "Just a sec", "Give me a sec", "Wait a sec", "Hold on a sec", "Hang on a sec", "Just one second", "Just one minute", "Wait for me", "Wait there", "Wait one second", "Wait one minute", "I need a minute", "I need a second", "I need a moment", "Stop it", "Stop there", "Stop here", "Stop right there", "Stop talking", "Be quiet", "Quiet", "Hush", "I'm on the phone", "Phone call", "I'm taking a break", "Taking a break", "Let me take a break", "Coffee break", "Water break", "Bathroom break", "Lunch time"], "Do(Pause)"],
    ["Keep going", "Goes on after a pause.", ["Keep packing", "Continue", "Continue packing", "Carry on", "Go on", "Go ahead", "Resume", "Resume packing", "Unpause", "Unpause it", "Start again", "Start packing", "Start packing again", "Start back up", "Let's go", "Let's get going", "Let's pack", "I'm back", "I'm here", "I'm ready", "I'm good", "Ready to go", "Ready to pack", "Back to work", "Back to packing", "Where were we", "Where was I", "Pick it back up", "Unpause that", "Unpause this", "Unpause packing", "Unpause the packing", "End pause", "End the pause", "End break", "End the break", "Stop pausing", "Undo pause", "Take it off pause", "Keep moving", "Keep it moving", "Keep it going", "Continue on", "Continue it", "Proceed", "Resume it", "Resume the packing", "Go", "Go again", "Go on then", "Start", "Start up", "Start it back up", "Start up again", "Start it again", "Begin", "Begin again", "Play", "Press play", "Hit play", "Pick up where we left off", "Where did we leave off", "Where did I leave off", "Let's continue", "Let's keep going", "Let's do this", "Let's do it", "Let's roll", "Let's get back to it", "Back to it", "I am back", "I am here", "I am ready", "We're back", "We're good", "We're ready", "Ready", "Ready again", "All set", "Good to go", "I'm all set", "I'm good to go", "Wake up", "Break is over", "The break is over", "Break's over"], "Do(Continue)"],
    ["Hold this order", "Puts it on hold, so it isn't packed now.", ["Hold this one", "Put it on hold", "Put this on hold", "Put this one on hold"], "Ask(Hold)"]
  ]],
  ["Paying for labels", [
    ["Pay for the labels", "Buys them. It only counts right after a price was read out.", ["Pay for the label", "Pay for them", "Pay for it", "Yes, pay for the labels", "Yes, pay for the label", "Yes, pay for them", "Yes, pay for it", "Buy the labels", "Buy the label", "Buy labels", "Buy them", "Buy it", "Yes, buy the labels", "Yes, buy the label", "Yes, buy them", "Yes, buy it", "Pay the labels", "Pay the label"], "Do(Buy)"],
    ["Cancel", "Says no to a price that was read out.", ["Cancel that", "Cancel it", "Never mind", "No", "Don't buy them", "Do not buy them", "Don't buy it", "Do not buy it", "Don't pay", "Don't do it", "Don't", "Forget it", "Forget about it", "Scratch that", "No, cancel", "No, don't"], "Do(Cancel)"],
    ["How much is the label?", "Looks up the price.", ["How much are the labels", "How much is it", "How much is postage", "How much is shipping", "What's the price", "What does it cost", "How much does it cost"], "Ask(Price)"],
    ["What does UPS cost?", "Gives one carrier's price. Works with USPS, UPS, FedEx and DHL.", ["How much is it with FedEx", "How much would DHL be", "What about USPS"], "Ask(Costs"],
    ["Use USPS", "Switches this group to that carrier.", ["Use UPS instead", "Switch to FedEx", "Change to DHL", "Go with the post office", "Ship it with UPS", "Send it with FedEx"], "Ask(Use"],
    ["Use the cheapest", "Looks for the lowest price.", ["Cheapest", "Cheapest one", "Cheapest shipping", "Ship it cheap"], "Ask(Cheapest)"],
    ["Use the fastest", "Looks for the quickest way there.", ["Fastest", "Fastest one", "Fastest shipping", "Ship it fast"], "Ask(Fastest)"],
    ["It weighs two pounds and four ounces", "Sets the weight of the box.", ["It weighs twelve ounces", "The weight is 1.5 pounds", "Set the weight to twelve ounces"], "Ask(Ounces"]
  ]],
  ["Questions", [
    ["Where is it?", "Says which shelf it's on.", ["Where are they", "Where is that", "Where are those", "Where do I find it", "What shelf", "Which shelf"], "Ask(Where)"],
    ["What's in it?", "Reads out what goes in the box.", ["What goes in", "What's in the box", "What do I pack", "What am I packing", "Read the order"], "Ask(WhatsIn)"],
    ["What box?", "Says which box it goes in, and its size.", ["Which box", "What size box", "What size is the box", "How big is the box", "What kind of box"], "Ask(Box)"],
    ["What's the note?", "Reads how to pack it and your own notes, in full.", ["Read the note", "Is there a note", "What does the note say", "How do I pack it", "How do I pack this"], "Ask(Note)"],
    ["Who is it for?", "Says who bought it.", ["Who is this for", "Who bought it", "Where is it going"], "Ask(Who)"],
    ["How many are left?", "Counts what's still to pack.", ["How many more", "How many orders", "How many groups", "What's left"], "Ask(HowMany)"],
    ["What can I say?", "Reads out the main commands.", ["Help", "What are the commands"], "Ask(Help)"]
  ]],
  ["Finding things", [
    ["Go to order 1042", "Opens that order. The end of its number is enough.", ["Open order 1042", "Find order 1042", "Show order 1042", "Jump to order 1042"], "Ask(Order"],
    ["Where is part 279838?", "Finds a part by its number, or by the end of it.", ["Find part 279838", "Go to part 279838"], "Ask(Part"],
    ["Where are the drain pumps?", "Finds a part by its name.", ["Find the drain pump", "Go to the drain pump"], "Ask(Find"]
  ]],
  ["When new orders come in", [
    ["Add them", "Puts the new orders on the list you're packing.", ["Add it", "Add them too", "Add them all", "Add those", "Add the new orders", "Add the new order", "Add them to this group", "Add them to the list", "Add these", "Add all of them", "Add all of those", "Put them on the list", "Put them in", "Include them"], "Do(Add)"],
    ["Not now", "Leaves them for another time.", ["Leave them for later", "Leave it for later", "Maybe later", "Later", "Not yet", "Save them for later"], "Do(Later)"]
  ]]
];
// Words that stand on the screens.
const TERMS = [
  ['To ship', 'Orders that haven’t gone out yet. The number beside Orders counts them.'],
  ['On hold', 'Orders you set aside. They stay out of packing until you take them off hold.'],
  ['Group', 'Orders with exactly the same things in them. You pack them one after another.'],
  ['Ship by', 'The day the store wants it sent. Today or Late shows when it’s close.'],
  ['Place', 'Where a part is kept, like Aisle 1, bin A-01.'],
  ['Practice label', 'A pretend label for trying things out. It costs nothing and can’t be mailed.'],
  ['Packing slip', 'The sheet that goes in the box and lists what’s in it.'],
  ['Picked', 'Orders with a tick, so you can print or pack several together.'],
  ['Test key', 'A key from Shippo that only makes practice labels.'],
];
S.wq = '';
const guideRows = () => {
  const esc = s => String(s).replace(/'/g, '’').replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const words = S.wq.toLowerCase().split(/\s+/).filter(Boolean), hit = (...t) => words.every(w => t.flat().join(' ').toLowerCase().includes(w));
  const off = wordsOff();
  const low = l => esc(l.map(x => x[0].toLowerCase() + x.slice(1)).join(', ').replace(/\bi('m| )/g, 'I$1').replace(/\b(usps|ups|dhl)\b/gi, x => x.toUpperCase()));
  // A few stand there, and the rest is one press away. A search shows the ones that it found.
  const more = (c, words) => { const got = words.length ? c.filter(x => words.every(w => x.toLowerCase().includes(w))) : [], few = got.length ? got : c.slice(0, 6), rest = c.filter(x => !few.includes(x)); return `<small>Also: ${low(few)}</small>${rest.length ? `<details><summary>${rest.length} more</summary><small>${low(rest)}</small></details>` : ''}`; };
  const say = GUIDE.map(([title, rows]) => { const r = rows.filter(([a, b, c]) => hit(title, a, b, c)); return r.length ? `<h3>${title}</h3><dl>${r.map(([a, b, c]) => { const on = [a, ...c].filter(w => !off.has(plainWords(w))); return on.length ? `<div><dt>“${esc(on[0])}”</dt><dd>${esc(b)}${on.length > 1 ? more(on.slice(1), words) : ''}</dd></div>` : `<div class="dim"><dt>“${esc(a)}”</dt><dd>${esc(b)}<small>Turned off</small></dd></div>`; }).join('')}</dl>` : ''; }).join('');
  const terms = TERMS.filter(t => hit('On the screen', t));
  return say + (terms.length ? `<h3>Words on the screen</h3><dl>${terms.map(([a, b]) => `<div><dt>${a}</dt><dd>${b}</dd></div>`).join('')}</dl>` : '') || `<p class="empty">Nothing matches “${esc(S.wq)}”.</p>`;
};
D.guide = () => `<div class="split"><h2>What you can say</h2><button class="btn sq" data-shut aria-label="Close">${icon('close')}</button></div>
  <p class="dim" style="margin-top:4px">Say only the command and nothing else, so normal talk never sets it off. “Please” and “okay” are fine. You can type all of these too.</p>
  ${S.far ? '' : `<p class="sm" style="margin-top:8px"><button class="link" data-wordsoff>Turn some off</button>${wordsOff().size ? `<span class="dim">. ${offSays()}</span>` : ''}</p>`}
  <input id="wq" type="search" placeholder="Search" aria-label="Search the words" value="${esc(S.wq)}" autocomplete="off" spellcheck="false"><div id="wrows">${guideRows()}</div>
  <p class="dim sm" style="margin-top:14px">For anything else, start with “computer”. That needs an AI helper, which you can connect in Settings.</p>`;
A.guide = () => { S.wq = ''; S.dialog = { kind: 'guide' }; draw(); };
document.addEventListener('input', e => { if (e.target.id === 'wq') { S.wq = e.target.value; $('#wrows').innerHTML = guideRows(); } });
