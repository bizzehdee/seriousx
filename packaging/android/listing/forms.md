# Answers for Play Console's forms

A draft for the owner to check and send ([#278](https://github.com/bizzehdee/seriousx/issues/278)). The owner answers for them. They follow what the client does, and [Google's page on data safety](https://support.google.com/googleplay/android-developer/answer/10787469), read on 2026-12-27.

## Data safety

Google calls data "collected" when the app sends it off the phone, also when only Microsoft gets it. So the answer is yes, though the developer receives nothing.

| Question | Answer |
|---|---|
| Does the app collect or share any of the required types of user data? | Yes |
| Is all of the user data encrypted in transit? | Yes |
| Can users ask for their data to be deleted? | Yes: "Sign out" in the settings deletes the account's data on the phone. The developer holds none, and Microsoft's own page deletes what Microsoft holds |

The types to declare:

| Type | Why | Collected | Shared | Required | Purpose |
|---|---|---|---|---|---|
| Personal info: User IDs | The Xbox user ID and the sign-in token go to Microsoft | Yes | No, see below | Required | App functionality, Account management |
| App activity: App interactions | The game that the user starts, and the controller's input during a session, go to Microsoft and the console | Yes | No, see below | Required | App functionality |

None of the other types leave the phone: friends, achievements, games and captures come to it from Microsoft. The search in the library stays on the phone, and there are no crash reports or statistics. The app sends no ID of the phone.

**Why "not shared":** Google leaves out what goes to another company because the user asked for it and expects it. Signing in to Microsoft and starting a game are that. Google's page has no example for an app like this one, so this is a reading of its rule, not its word. "Shared" for both, with the same purposes, is the more cautious answer.

**Network addresses:** Google has no type for them, and asks for them to be declared by their use. They serve only to connect the phone to the console, and not to find a place.

## Access for reviewers

The whole app is behind a sign-in, so choose that all or some of it is restricted. Google asks for details that work at any time, from any country, more than once and without a code sent to somebody's phone. So saying what a user needs is not enough: give an account.

- Use a Microsoft account made only for this, without two-step verification, and with nothing private in it.
- The cloud is the only way in that needs no console. The account needs a Game Pass plan with cloud gaming.
- Type the account's name and password in Play Console only.

The text for "Any other instructions":

```text
SeriousX streams games from the user's Xbox console or from Xbox Cloud Gaming. The account below has Game Pass, so no console is needed.

1. Open the app. It shows a code.
2. On any device, open https://www.microsoft.com/link, enter the code, and sign in with the account below.
3. The app opens by itself. All menus work by touch.
4. Open "My library", choose a game with a cloud on its picture, and choose "Play in the cloud".
5. To play, connect a game controller to the phone by Bluetooth or USB. Without one the game still shows on the screen.
6. Touch the screen during a session for the bar with "End session".

Xbox Cloud Gaming is offered only in some countries. Where it is not, the menus work, but a session does not start.
```

## Content rating

The questions show only in Play Console. What the answers should say:

- The app itself has no violence, sexual content, bad language, drugs or gambling.
- It shows games that the user has or that their plan includes. These have ratings of their own, and can be for adults. Say so wherever the form asks about content that is not part of the app.
- Users cannot write to each other in the app. It does not show others where the user is, and sells nothing.
- The app is no web browser.

## The rest

| Form | Answer |
|---|---|
| Ads | None |
| Target audience | 18 and over, as the games can be for adults. It also keeps the app out of the rules for children's apps |
| News app, health app, government app, financial features | No |
| Advertising ID | Not used |
| Privacy policy | https://www.darrenhorrocks.co.uk/apps/seriousx/privacy/ |
