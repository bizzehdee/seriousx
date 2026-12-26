# COPR runs `make -f .copr/Makefile srpm outdir=<folder>` as root in a
# container with a network, to make the source package of a tag release/X.Y.Z
# (#219). VERSION and COMMIT replace the tag's, to try it without one.
COMMIT ?= HEAD
VERSION ?= $(patsubst release/%,%,$(shell git describe --tags --exact-match --match 'release/*' $(COMMIT)))

.PHONY: srpm
srpm:
	dnf install --assumeyes cargo git-core perl-interpreter rpm-build xz
	test -n "$(VERSION)"
	bash packaging/linux/vendored-source.sh "$(VERSION)" "$(COMMIT)" "$(outdir)"
	sed 's/^Version:.*/Version:        $(VERSION)/' packaging/linux/seriousx.spec > "$(outdir)/seriousx.spec"
	rpmbuild -bs --define "_sourcedir $(outdir)" --define "_srcrpmdir $(outdir)" "$(outdir)/seriousx.spec"
