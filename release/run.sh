#!/usr/bin/env bash

cd $( cd -- "$( dirname -- "${BASH_SOURCE[0]}" )" &> /dev/null && pwd )

podman build --tag graphemy_build .
podman run --mount type=bind,src="..",target="/graphemy" -w "/graphemy" graphemy_build

cd -