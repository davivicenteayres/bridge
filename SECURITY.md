# Security

What Bridge protects, how, and what it does **not** protect. Each part states its own limits.

**How much this has been checked:** changes to the connection between computers are read by a second AI agent before they go in, and come with tests. Nobody outside the project has reviewed it, and nobody has searched it for ways to break in.

**Found a problem?** Please don't open a public issue. Use **Report a vulnerability**, in this repository's Security tab, and say what you saw and how to repeat it.

## Who decides

- **You** decide. Whatever changes one of your computers needs your approval.
- **Agents** ask. They never give orders.
- **The other computers, the accounts server, and the relay** are treated as outside text: everything is checked.
- **A program already running as you** is beyond what Bridge can stop. Where that matters, this page says so.

## Your computers, connected to each other

This is the job of `bridge-host`. It only starts when a computer has been joined, or when you ask to sign in or join. It refuses to run as administrator or root.

- **Joining:** each computer shows a 6-digit number. You type each one's number into the other and confirm: Touch ID or password on a Mac, Windows Hello on Windows, the terminal on Linux. Each exchange allows one try, expires after 5 minutes, and there are 10 a day.
- **The tunnel** is encrypted end to end, with X25519 and ML-KEM-768. Only computers on the list get in.
- **Every order is signed** for that computer and that connection, works once, and lasts 60 seconds. The receiver checks it.
- **What asks for confirmation:** on a computer that controls others, starting, messaging and moving each ask every time. On one that only receives, and for viewing or stopping agents, one confirmation a day is enough.
- **Starting from afar** only works with a preset you marked, in the default folder or one of that computer's project folders.
- **The signing key** is created in the Secure Enclave or the TPM and never leaves it. On Linux it is a file only your user can read.
- **A second computer that controls the same server machine** only gets in with a yes from one that already controls it.
- **The list of computers** is kept on disk, signed, and checked when Bridge opens. If anything doesn't match, nobody gets in.

**Limits:**

- A program already running as you on a controlling computer can ask the chip for signatures. With the day's pass, that is enough to command a computer that only receives. On the others it still needs your confirmation, but it can make the box appear. **If a confirmation box appears and you didn't ask for anything, cancel it.**
- The Windows Hello box doesn't show what it is signing, and it accepts the PIN. What you are approving is on Bridge's screen, before it.
- On Mac and Windows, a program already running as you can sign the list. It can't invent a bridge, but it can remove one or empty the list. On Windows it can also start `bridge-host` itself.
- On Linux, whoever runs as your user, agents included, or is root, speaks for that computer, changes its list, and can ask for `login` and `join`. A computer that only receives gives no orders to the others.
- On Linux, whoever manages to put back an old copy of the list brings back a forgotten computer. On Mac and Windows, only if that bridge's key was never erased; Bridge tries again when it opens.
- A controlling computer that was taken over can make the others forget good computers, and a stolen one already forgotten can still cut bridges between the good ones. A bridge is lost; nobody gains one.
- A stolen computer that never talks to the server doesn't hear that it left the account. "Forget", on the others, cuts it off from them.
- **A copy of a Linux server machine doesn't know what the original learns later.** The key there is a file, so copying the machine copies the key. Each computer that controls it gives it a mark and changes it as they talk. When the one that answers holds the wrong mark, Bridge stops talking to both, before any order, and tells you. The agents there keep running. **Limits:** it is noticed at the next change of mark, which only happens when they talk: with the original off, the copy passes for it. Bridge can't tell which of the two is the good one. An old backup put back looks the same as a copy.
- **A Mac or Windows disk copied to another machine opens no bridge:** the list only opens with the key in that computer's chip. **Limits:** a virtual machine copied together with its virtual chip is not noticed. Whoever steals only the `identity` file of a Mac or Windows, and uses a program of their own, can give no orders, but can receive what you send there.
- **Forgetting a computer also removes from the server machine the ones it let in.** Check which those are before you forget it.
- **Whoever orders a forgetting, with their own confirmation, stays in the Linux machine that only receives,** even if the forgotten computer had let it in there. For that, the order has to arrive before another computer's notice. If a fourth computer hears of it from a third and reaches the Linux machine first, whoever gave the order loses that bridge too. It comes back from the Linux terminal, with `bridge-host join`; if another controlling computer is still there, with its approval. You confirm once for each such machine. On Windows the Hello box carries no words of ours, so with two of them you see two identical boxes: the names are in the sheet before. And a lost computer that convinces one that still controls can, through it, remove another.
- Switching accounts gives this computer a new identity, and the others aren't told: forget the old one there.
- **Starting over doesn't pass in the middle of a move.** An agent whose move advanced in the last 10 minutes always refuses it. For one that left and was never confirmed, the terminal asks, naming the agent. With a yes, the agent may be opened here again; Bridge doesn't open it, and can't tell whether it is also open on the other computer.
- **The computer that receives keeps a record when another one starts, stops, messages or moves an agent, or looks at its code, and tells you.** Nothing else another computer asks goes in, such as an order to forget a computer or a request for approval. The record says which computer, what kind of request, whether it came directly or over the internet, when, and how it ended; never the text of a message, nor the agent's name. It is written before the order is obeyed, stays only on that computer for 90 days, even after you forget the other one, and is in that computer's panel or, on Linux, in `bridge-host used`. A Mac or Windows also shows a system notice the first time a computer uses it, and then at most once a day for each. **Limits:** there is no notice on Linux, with Bridge's notices off, while Bridge is in front, for refused requests, or for someone who only looked at code. Looking at the list of agents isn't recorded. A computer you have already forgotten is turned away at the door, before it can ask for anything, and that isn't recorded either: its card only shows what it did or tried before, so don't count on it to tell you that a lost computer is trying to get back in. Requests of the same kind on the same day share one line. If the disk refuses the record, the order is still obeyed and the list says something may be missing. The record isn't signed: whoever runs as your user can change or delete it.
- **On Linux, an agent can do whatever your user can.** If your user has `sudo` without a password, common on rented machines, that is everything. `bridge-host join` says so before the numbers when it finds that rule, and joins anyway. It only looks when your user is in an administrators' group, and stays quiet when it can't tell.
- A message to an agent sits for a moment on the `claude` command line, where other users of that computer may read it, and then in the conversation.

## The account, the server and the relay

The accounts server only exists so your computers can find each other. The relay is for when the network won't let them connect directly. The code of both is not here. The app treats them as hostile: they can't open a bridge, can't sign orders, and can't read what passes between two computers.

- **What the server keeps:** your GitHub or Google account number, scrambled with a key of its own; the computers' identities, each one's system, when it joined, whether it joined by code, and which have a bridge to each other; when computers joined in the last day; "forget" notices, with who told whom; a request to delete the account; and how many bytes the account sent through the relay that month.
- **What it doesn't keep:** name, photo and e-mail. The name and the photo's address pass through once, at sign-in, on their way to your computer.
- **Before you sign in,** the Bridge asks the server which sign-ins it has, and only when a screen or a terminal is about to offer them. The question says nothing about you or this computer, but the server sees the address it came from, as with any visit. Until there is an answer, only GitHub is offered. A Bridge you never sign in with, and whose sign-in screen you never open, doesn't call the server.
- **After you delete the account,** each computer's identity and the date stay for 30 days, so it can be told.
- **The photo** only comes from `avatars.githubusercontent.com` or `lh3.googleusercontent.com`, over `https`, up to 128 KB, and is checked again before it is shown. The nickname and photo go to your other controlling computers over the encrypted connection, and prove nothing. On the Mac the photo is opened inside the app itself; on Windows, in the window's isolated part.
- **No account, no connections:** when you sign out, or the account ends, `bridge-host` closes everything and doesn't run an order that was on its way. Only a clear answer from the server does this; an error or silence changes nothing.
- **Each computer's last address** is kept for up to 7 days, so they can find each other while the server is down.

**Limits:**

- **Only accounts we let in can sign in for now.** Anyone else is told it isn't open yet.
- **The relay slows down:** past 200 GB in a month, the account drops to 256 KB/s per computer. It is never cut off.
- **Whoever gets into your GitHub or Google account gets into your Bridge account.** They don't gain a bridge. They show up in the list, with "This wasn't me".
- **A sign-in code sent to you by someone else puts their computer in your account.** Only type a code that appeared on a computer of yours.
- **Any computer in the account can ask to delete it.** Bridge first asks for Touch ID or the password on a Mac, or Windows Hello on Windows, and then for a new sign-in with GitHub or Google. On a computer with neither set up, only the sign-in is left, and the screen says so. We have not tested what Windows Hello answers when the computer is used over Remote Desktop. The app is what asks for the confirmation: a program already running as you can go around it, and then the sign-in is what protects the account. It goes 7 days later: the others are told, and the oldest ones can cancel. Only an account that never had a second computer is deleted right away.
- **A computer that only receives has no say in the account.** It can't cancel a deletion or take anyone out, and if it forgets another computer, only the bridge between them ends. To join again, it starts over as a new computer. This also holds for one that joined by code and later signed in with the browser.
- If one that only receives joined the account before your Mac or Windows, a computer that came in between them is older than yours, and yours can't take it out. Check the list when you join.
- Whoever controls the server knows which computers have a bridge to each other, can hide one from another, or can stop answering.
- **The links between your other computers are drawn from what the server says.** They are a picture: they give no access, and a false one opens nothing. A computer's own bridges always come from its own signed list. Only a computer that already has a bridge in the group is told them, by number and never by identity. One that entered by code is told only its own, and one that is in the account with no bridge is told none. **Limit:** whoever takes over one that entered by code and also gets into your account can see all the links, by signing in there through the browser or by saying it has a bridge to another computer of theirs. They see numbers and systems, not names or identities.
- **Your computers tell each other what the ones they know are called,** through the tunnel and never through the server. Only one that controls is asked for names or believed, and two that disagree give no name. A told name is only a label on that screen: it never appears when you add a computer, or in Touch ID, Windows Hello or a refusal. It is kept in memory, and goes when the one that told it is forgotten. So whoever takes over a computer that controls learns which of your others are linked, and their names.
- The relay sees which identity talks to which, when, and how much. It doesn't see the content, or whose they are.
- **For the accounts server, the relay and the photos, Bridge checks the certificate against its own built-in list first,** and asks no one. Only when the list doesn't know the authority does it ask your system. So whoever installs an authority on your computer, such as a company or an antivirus, can pass for the server or the relay: they see what it would see, and can hide a computer or stop answering. They can't read what passes between two computers or get into a bridge: that depends on the computers' own keys.
- **What that leaves out:** for a certificate the built-in list accepts, Bridge doesn't ask whether it was revoked, and an authority you removed from your system is still accepted. For one your system accepts, Windows may ask that authority over plain HTTP whether the certificate is still valid. If there is no answer, Bridge connects anyway.
- A forgotten computer can keep passing through the relay for up to 5 minutes, or an hour while the accounts server is down. The others refuse it all the same.
- Someone in your account can keep "Join" busy and delay a joining. They can't get into it without the numbers.
- An old copy of the server brings back a computer already forgotten in the account. Your computers keep refusing it.
- The server's clock decides the 7 days of an account about to be deleted: a jump of less than a day shortens them, and a clock that goes back can lengthen them.
- If the server says it doesn't know this computer, Bridge asks you to sign in again and only cuts off 7 days later, if the server repeats it.
- If the file that holds the account is damaged, Bridge closes the connections until the server answers. If the computer had been in another account before, the old bridges may reopen.
- A kept address may come to belong to someone else. They don't get in, but they see the identity being looked for. And the fixed port lets whoever watches the network recognize the same computer from one run to the next.
- GitHub limits sign-in codes per hour, and the server limits open requests. Whoever uses them up blocks new sign-ins for a while, and doesn't affect anyone already signed in.
- The relay port that tells each computer its address can answer with up to 3 times what it receives, the limit in the QUIC standard.

## An agent that changes computers

- **All or nothing:** if something fails, the agent goes back to running where it was. When that would lose part of the conversation, nothing is replaced, and the screen shows the move as stuck.
- **Files** are checked by SHA-256 on arrival, and the origin only loses them afterwards. Links are never followed.
- **Awake on one computer only,** between the Mac and the home Windows: before moving, Bridge stops the agent and takes it off Claude's list, so nothing else wakes it halfway. One that can't leave the list is checked before each step, and if it wakes, the move stops and is undone.
- **Code that arrives is checked by git before it enters the repository.** An object git would never make, such as a file named ".git" or "..", is refused.
- **The code** goes without what git ignores (`.env` and the like). Anything that changes Claude's orders (`.claude/`, `.mcp.json`) only applies after you see it and accept it. Once accepted, the same set of files in the same project isn't asked about again; a changed one is. What comes from a computer that only receives opens in a separate folder.
- **To show what would go,** the other computer names the new files, the branch and the commits. That needs the day's confirmation.
- **When code comes from a computer that only receives,** the repository address it gives isn't saved: whoever chose it would receive your next `git push`.
- **"Never leaves here":** folders you mark on the Mac send no agents. If the list can't be read, nobody leaves.
- **The same agent awake on two computers:** you choose which one stays. The other stops, and its conversation is kept, never deleted.

**Limits:**

- **The conversation that arrives is not trusted:** whoever delivers it may have changed it. So it opens without skipping permissions and without reading outside the folder, except between two controlling computers, with a preset you marked. Between those two, the other's word about where it has been is accepted.
- **A conversation that went through a computer that only receives stays marked,** even if it later arrives from one that controls.
- The mark follows the conversation's id. A copy opened under another id doesn't carry it.
- A program already running as you can write to the list of accepted files, just as it can change `.claude/` directly.
- The conversation and its saved results may contain what the agent read, secrets included.
- **The same agent can end up running on both computers, if you tell it to.** "Start here anyway" is for when the other one doesn't answer, and the screen says beforehand what may happen.
- An agent that couldn't leave Claude's list may still wake between the last check and its start on the other computer. Bridge checks again at the end and names it.
- **What someone changes in the project folder during a move is not deleted,** between the Mac and the home Windows. In the folder the agent leaves, if anything changed meanwhile, Bridge cleans nothing and says so. Before undoing in the folder where it arrived, Bridge keeps everything there in a commit under `refs/kiwibridge/guardado/` and says which; if it can't, it doesn't undo the code. Two gaps remain: what is written between that check and the next command, and a file that git both tracks and ignores, deleted by the agent and created again by someone else.
- The record of a move made by an old version may hold a token from that version. Bridge gives it back once, never on the command line, when the agent returns or the move is undone. New versions write no token.

## The Mac and the home Windows

- **The Mac calls Windows** over the `ssh` you already set up, and opens no port. Bridge doesn't change your keys or `known_hosts`, and trusts what is there.
- **The link,** off by default, lets Bridge on Windows ask things of the Mac, from a closed list. Reading is free. Whatever changes the Mac needs Windows Hello, and the signature works once, for 2 minutes, and only for that action.
- **Registering the Windows key on the Mac** needs Touch ID, after you compare a 6-digit code on both. The Mac's password is accepted only when Touch ID can't be used at all: no sensor, no finger registered, or the sensor out of reach, as with the lid closed. Too many failed tries don't count as that.
- **Forgetting Windows** makes Bridge stop using `ssh` with it, also after reopening.

**Limits:**

- **That connection usually enters Windows as administrator.** Whoever has the Mac's `ssh` key has the Windows computer. With the link on, one such session is open all the time.
- The 6-digit code is the only thing tying the key to your Windows. Whoever accepts without comparing may register another program's key.
- A program already running as you on Windows can take the link's place and bring it down. That gives it no power over the Mac.
- Forgetting doesn't remove the `ssh` key from Windows: it keeps working outside Bridge until you delete it. If Bridge can't tell which computer is the home one, access stays, and the screen says so.
- "Send to Windows", on the Mac, doesn't ask for confirmation yet.

## Agents, permissions and Claude Code

- **A message to an agent that acts without asking (⚡) does whatever it says.** Read it before approving.
- **Trusting a folder** lets what it brings run: the repository's permissions, hooks, plugins and servers. If you tell Bridge it may accept Claude Code's prompts by itself, that includes a repository you just cloned.
- **Accepting ⚡ mode** covers every ⚡ session on that computer, for good.
- **"Read files outside the folder",** off by default, lets the agent read any file in your user folder, keys included. Off, it forbids nothing: your `deny` rules do that. A hook alone doesn't notice links. It applies to agents started from then on, and turning it off doesn't change those already started. It is not proven on Windows yet.
- **Your hooks apply to every agent.** Bridge only turns them off in a `claude` with no agent, which opens to answer a prompt and closes right after.
- **Stopping an agent takes it off Claude's list,** so nothing else wakes it. It stays on the list, stopped, when it works in a Claude worktree (removing it could delete the worktree, with what git ignores there), when Claude refuses, or when it has options Bridge doesn't know.
- **An agent's first message** stays in the conversation, in Claude Code's history and, for a moment, on the command line. An invite or a password pasted there works until it expires or is used.

## Builds agents ask for

Bridge doesn't run them. An old version let an agent ask the Mac for a build; that left the app, which now reads no requests and, on opening, deletes the list of agents that were allowed.

**What it can't delete:** if you installed the old build gate with the admin password, its user, its `sudo` rule and its program are still there. Nothing in Bridge uses them, but the rule still lets your account run that program without a password. To remove it all, in the Terminal, with the admin password, the rule first:

```sh
sudo rm -f /etc/sudoers.d/kiwibridge
sudo rm -rf /usr/local/libexec/kiwibridge /usr/local/etc/kiwibridge /Users/Shared/kiwibridge
sudo sysadminctl -deleteUser kiwibuild
sudo dseditgroup -o delete kiwibuild
```

Your list of commands was in `/usr/local/etc/kiwibridge/commands.json`: copy it first if you want to keep it. At the end, `ls -d /Users/kiwibuild /etc/sudoers.d/kiwibridge` should say that neither exists.

## On this computer

- **Bridge neither keeps nor asks for** passwords, `ssh` keys or API tokens.
- **What comes from outside** is checked before it goes into a command or a path.
- **Its files** stay in your user folder, closed to other users. On Windows, the system and administrators can read them too. None holds a password. Two kinds hold a key: `identity`, which proves which computer this is and, on Linux, also signs for it; and, on a Mac, the signing keys, which only open in that Mac's chip. Only the record of a move made by an old version may hold a token, until it is given back.
- **The log** keeps the shape of commands, not their content. Messages, invites and tokens don't go in, and the name of your folder is removed.
- **The Windows app's window** only loads what came inside the app and has no plugin permissions. It opens no debugging port.
- **On Windows,** Bridge writes a single registry value, to start with the system, and only if you turn that on.
- **Dependencies** have fixed versions. CI refuses RustSec advisories and licenses outside the list in `tauri/deny.toml`. There is one exception today: RUSTSEC-2026-0543, for `chrono`, which has no maintainer and comes with iroh. It has no known flaw, and the exception goes when iroh replaces it.

- **Erasing Bridge's data,** in Settings, in the Windows uninstaller or with `bridge-host erase` on Linux, deletes the keys, the list of computers, the record of what they asked here, presets, settings, history and the log, and takes this computer out of the account. It stops before deleting anything if an agent is halfway through a move, paused and waiting to come back, or came from Windows and hasn't gone back, or if work of yours is kept in that folder. Agents, conversations and code stay.

**Limits:**

- **No version is signed with a paid certificate yet.** The Mac and Windows say they don't know who made it. The SHA-256 that comes with each one shows a damaged download, not who made it.
- After you erase, your other computers still list this one, with no connection, until you forget it there. If the server didn't answer, it also stays in the account until you remove it from another computer. Bridge says so when it happens.
- Dragging Bridge to the Trash on a Mac leaves its data behind: erase it first, in Settings.

## Licenses outside the list

- **MPL-2.0:** `cssparser`, `cssparser-macros`, `dtoa-short`, `selectors` and `option-ext`, used unchanged.
- **Zlib:** `foldhash` and `slotmap`.
- **CDLA-Permissive-2.0:** `webpki-roots`, the web's list of authorities.
