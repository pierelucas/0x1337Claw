IMAGE_NAME    = ox1337claw
IMAGE_TAG     = stagex
IMAGE_FAT_TAG = stagex-fat

.PHONY: build build-fat extract extract-fat shell-debug clean

build:
	podman build -t $(IMAGE_NAME):$(IMAGE_TAG) --target package -f Containerfile .

build-fat:
	podman build -t $(IMAGE_NAME):$(IMAGE_FAT_TAG) --target package-fat -f Containerfile .

extract:
	@if ! podman image exists $(IMAGE_NAME):$(IMAGE_TAG) 2>/dev/null; then \
		$(MAKE) build; \
	fi
	podman create --name ox1337claw-extract $(IMAGE_NAME):$(IMAGE_TAG)
	podman cp ox1337claw-extract:/usr/bin/ox1337claw .
	podman cp ox1337claw-extract:/usr/bin/zerocode .
	podman rm ox1337claw-extract
	ls -lh ox1337claw zerocode

extract-fat:
	@if ! podman image exists $(IMAGE_NAME):$(IMAGE_FAT_TAG) 2>/dev/null; then \
		$(MAKE) build-fat; \
	fi
	podman create --name ox1337claw-fat-extract $(IMAGE_NAME):$(IMAGE_FAT_TAG)
	podman cp ox1337claw-fat-extract:/usr/bin/ox1337claw .
	podman cp ox1337claw-fat-extract:/usr/bin/zerocode .
	podman rm ox1337claw-fat-extract
	mv ox1337claw ox1337claw-fat
	ls -lh ox1337claw-fat

shell-debug:
	podman run --rm -it \
		--entrypoint /bin/sh \
		docker.io/stagex/pallet-rust@sha256:abe9b95c93a5afa271f69fcd5eb18c8cd405fe5df6491a63c9418e3a170573dc

clean:
	-podman rmi $(IMAGE_NAME):$(IMAGE_TAG) $(IMAGE_NAME):$(IMAGE_FAT_TAG) 2>/dev/null
	rm -f ox1337claw zerocode ox1337claw-fat
