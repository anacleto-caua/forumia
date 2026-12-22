# The image tasks start from. Build it in bench/:
#   docker build -f base/forum.Dockerfile -t forumia-bench-base .
# with the Linux `forum` in build/linux/. `forum` is a launcher that logs each
# call (forumlog.c); the real binary is /opt/bench/forum. Same in every arm.
FROM forumia-bench-tools AS log
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev
COPY base/forumlog.c /src/forumlog.c
RUN cd /src && gcc -O2 -Wall -static -DLAUNCHER forumlog.c -o forum && gcc -O2 -Wall -shared -fPIC forumlog.c -o forumlog.so -ldl

FROM forumia-bench-tools
COPY build/linux/forum /opt/bench/forum
COPY --from=log /src/forumlog.so /opt/bench/forumlog.so
COPY --from=log /src/forum /usr/local/bin/forum
RUN chmod +x /opt/bench/forum && forum --version && git config --system init.defaultBranch main && git config --system user.name dev && git config --system user.email dev@example.com && git config --system safe.directory '*'
