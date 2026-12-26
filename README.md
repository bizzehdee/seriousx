# SeriousX

Play games from your own Xbox console on a Windows or Linux PC.

## Before you start

Turn on remote play on your Xbox Series X|S or Xbox One. Xbox Support explains how: [How to set up remote play](https://support.xbox.com/help/games-apps/game-setup-and-play/how-to-set-up-remote-play).

## Download

Get the latest version from the [releases page](https://github.com/bizzehdee/seriousx/releases/latest).

## Install

### Windows

1. Download the file that ends in `.msi`.
2. Open it and follow the steps.
3. Start SeriousX from the Start menu.

Windows may say it protected your PC. Select **More info**, then **Run anyway**.

If you do not want to install anything, download the `.zip` file instead, unzip it, and open `seriousx.exe`.

### Linux

**Ubuntu 24.04, 26.04 and 26.10:** add the [SeriousX PPA](https://launchpad.net/~bizzehdee/+archive/ubuntu/seriousx), then install:

```
sudo add-apt-repository ppa:bizzehdee/seriousx
sudo apt install seriousx
```

New versions then arrive with your system's other updates.

**Debian 13 or later, or Ubuntu 24.04 or later without the PPA:** download the file that ends in `.deb`, then run:

```
sudo apt install ./seriousx_*_amd64.deb
```

**Fedora 44 or later:** download the file that ends in `.rpm`, then run:

```
sudo dnf install ./seriousx-*.x86_64.rpm
```

Start SeriousX from your applications menu.

**Any other Linux:** download the file that ends in `.tar.gz`, unpack it, and run `seriousx` from the folder it makes.

### Build it from source

You need [Git](https://git-scm.com/downloads) and [Rust](https://rustup.rs) 1.97 or later.

**Windows:** the Rust installer offers to install the Visual Studio C++ Build Tools. Accept it, as the build needs them. Then run in PowerShell:

```
git clone https://github.com/bizzehdee/seriousx.git
cd seriousx
cargo build --release --locked
.\target\release\seriousx.exe
```

**Linux:** install a C compiler, `pkg-config` and the ALSA development files. On Ubuntu and Debian:

```
sudo apt install build-essential pkg-config libasound2-dev
```

On Fedora:

```
sudo dnf install gcc pkgconf-pkg-config alsa-lib-devel
```

Then run:

```
git clone https://github.com/bizzehdee/seriousx.git
cd seriousx
cargo build --release --locked
./target/release/seriousx
```

## New versions

With the Ubuntu PPA, your system updates SeriousX. On any other system, SeriousX asks once whether it may check GitHub for new versions when it starts, and then shows a line when there is one. You can change this in **Settings**, under **Network**.
