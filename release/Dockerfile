FROM rust:latest
RUN rustup update
RUN rustup target add x86_64-pc-windows-gnu
RUN apt-get update
RUN apt-get install zip -y
RUN apt-get install gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64 -y

CMD ./release/build_release.sh