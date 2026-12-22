FROM forumia-bench-tools
COPY forum /usr/local/bin/forum
RUN chmod +x /usr/local/bin/forum && forum --version && git config --system init.defaultBranch main && git config --system user.name dev && git config --system user.email dev@example.com && git config --system safe.directory '*'
