FROM node:22.23.5-bookworm-slim AS builder

WORKDIR /app

RUN corepack enable && corepack prepare pnpm@11.13.0 --activate

COPY package.json pnpm-lock.yaml .npmrc ./
RUN pnpm install --frozen-lockfile --config.engine-strict=false

COPY . .
ARG VITE_APP_TITLE=Jade IAM
ARG VITE_API_BASE_URL=
ENV VITE_APP_TITLE=$VITE_APP_TITLE
ENV VITE_API_BASE_URL=$VITE_API_BASE_URL
RUN pnpm build

FROM busybox:1.37
COPY --from=builder /app/dist /dist
CMD ["sh", "-c", "mkdir -p /target && rm -rf /target/* /target/.[!.]* /target/..?* 2>/dev/null || true; cp -a /dist/. /target/"]
