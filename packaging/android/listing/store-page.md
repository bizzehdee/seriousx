# SeriousX on Google Play

What the owner puts in Play Console by hand ([#278](https://github.com/bizzehdee/seriousx/issues/278)). Each statement has to be true of the app: change this file when the app changes.

- **App or game:** App
- **Category:** Entertainment
- **Price:** free, with no ads and no purchases
- **Email address:** the one in the [privacy policy](privacy-policy.md)

## Name

```text
SeriousX
```

## Short description

At most 80 characters.

```text
Play your Xbox console or the cloud on your phone. Needs a controller.
```

## Full description

At most 4000 characters.

```text
SeriousX streams games to your phone, from your own Xbox console or from Xbox Cloud Gaming.

WHAT YOU NEED
• A Microsoft account
• An Xbox Series X, Series S or Xbox One with remote play turned on, or a Game Pass plan that includes cloud gaming
• A game controller connected to your phone. There are no buttons on the screen to play with
• A good connection, best of all 5 GHz Wi-Fi

PLAY
• Start a session on your console, or in the cloud
• Turn your console on from standby, and off again
• 720p to save the battery, or your console's full resolution
• Show the whole picture, stretch it, or crop it to fill the screen

YOUR LIBRARY
• The games on your console and in the cloud, together
• Search, sort and filter them, mark favourites, and hide what you do not play
• Install a game that you own on your console, or remove one
• See your achievements and how long you have played
• See which friends are online, and what they play

KEEP THE GOOD MOMENTS
• Take screenshots and record while you play
• Save the last moments with instant replay
• Look at the screenshots and clips that your console saved

YOUR CONTROLLER
• Give its buttons other jobs
• Rumble, where your controller and phone support it

PRIVATE
• No ads and no tracking
• SeriousX has no servers of its own. It talks only to Microsoft's services and your console
• You sign in on Microsoft's own page. SeriousX never sees your password

In English, French, Spanish and Brazilian Portuguese. A session ends when you leave the app.

SeriousX is an independent app. Microsoft did not make it, and does not endorse or support it. Xbox and Game Pass are trademarks of the Microsoft group of companies.
```

## Pictures

In [`graphics/`](graphics). The consoles, friends, games and covers in them are made up. The app's own code draws them, with the size and scale of a phone's screen, so take them again when a screen changes:

```bash
SERIOUSX_LISTING="$PWD/packaging/android/listing/graphics" cargo test -p seriousx-app --lib listing_pictures -- --ignored
```

| File | For |
|---|---|
| `icon-512.png` | App icon |
| `feature-graphic-1024x500.png` | Feature graphic |
| `screenshot-*.png` | Phone screenshots, in the order of their numbers |
