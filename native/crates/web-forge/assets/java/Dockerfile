FROM maven:3-eclipse-temurin-21 AS build
WORKDIR /src
COPY pom.xml .
COPY src src
RUN mvn -B -q -DskipTests package

FROM gcr.io/distroless/java21-debian12:nonroot
WORKDIR /srv
COPY --from=build /src/target/{{NAME}}-1.0.0.jar /srv/app.jar
ENV PORT=8080
USER nonroot
EXPOSE 8080
ENTRYPOINT ["java", "-XX:+UseZGC", "-XX:MaxRAMPercentage=75", "-jar", "/srv/app.jar"]
