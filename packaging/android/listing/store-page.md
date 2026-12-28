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
Play games from your Xbox or the cloud on your phone. Needs a controller.
```

## Full description

At most 4000 characters.

```text
Play your Xbox on your phone. SeriousX streams games from your own console, or from Xbox Cloud Gaming if your Game Pass plan includes it.

You'll need a controller connected to your phone, because there are no touch controls for games. To play from your console, turn on remote play in its settings first. It works with the Xbox One, Series S and Series X, and 5 GHz Wi-Fi is best.

You can also browse your games, install them on your console, see what your friends are playing, and take screenshots or record while you play. It streams at 720p to go easy on your battery, but you can switch to full resolution in the settings.

It's free, with no ads or tracking. You sign in on Microsoft's own page, so SeriousX never sees your password.

SeriousX is an independent app. It isn't made, endorsed or supported by Microsoft. Xbox and Game Pass are trademarks of the Microsoft group of companies.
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
