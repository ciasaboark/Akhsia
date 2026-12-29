// Release builds, for release/* branches.
//
// The branch is named for the version it releases, which must be Cargo.toml's version: release/0.2.0, or a
// pre-release such as release/2.0.0-alpha.1. Cargo.toml is the only place the version is kept; the packaging scripts
// give it to cargo-packager.
//
// The packages are kept with the build: Akhsia-<version>-linux-amd64.AppImage and the Windows
// Akhsia-<version>-windows-amd64-portable.zip and -setup.exe. They are in dist/, and nothing else is. The website of
// the same version is kept beside them, as website/Akhsia-<version>-website.tar.gz.
//
// If Jenkins sets AKHSIA_RELEASE_JOB (Manage Jenkins > System > Global properties) to a job's full name, that job may
// copy this build's packages, and a successful build starts it with RELEASE_BRANCH and BUILD naming this build.
// Without it, the build stops once the packages are kept.
pipeline {
    agent none

    options {
        timestamps()
        timeout(time: 4, unit: 'HOURS')
    }

    stages {
        stage('Check version') {
            agent { label 'linux-x64' }
            steps {
                script {
                    // Job properties are set here rather than in options, so that the release job comes from Jenkins.
                    // A push while the branch is building stops that build: only the newest commit is worth building.
                    def jobProperties = [
                        disableConcurrentBuilds(abortPrevious: true),
                        buildDiscarder(logRotator(numToKeepStr: '10', artifactNumToKeepStr: '5')),
                    ]
                    if (env.AKHSIA_RELEASE_JOB) {
                        jobProperties << copyArtifactPermission(env.AKHSIA_RELEASE_JOB)
                    }
                    properties(jobProperties)

                    def branchVersion = env.BRANCH_NAME.replaceFirst('^release/', '')
                    if (!(branchVersion ==~ /[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?/)) {
                        error("Name a release branch for its version, such as release/1.2.0 or release/2.0.0-beta.1, not ${env.BRANCH_NAME}.")
                    }
                    def cargoVersion = versionIn(readFile('Cargo.toml'))
                    echo "Branch ${env.BRANCH_NAME}: Cargo.toml ${cargoVersion}"
                    if (branchVersion != cargoVersion) {
                        error("The branch is for ${branchVersion}, but Cargo.toml says ${cargoVersion}. Set the version in Cargo.toml.")
                    }
                }
            }
        }

        stage('Build') {
            parallel {
                stage('Linux x64') {
                    agent { label 'linux-x64 && docker' }
                    steps {
                        sh 'ci/linux/build.sh'
                    }
                    post {
                        success {
                            archiveArtifacts artifacts: 'dist/*.AppImage', fingerprint: true
                        }
                        cleanup {
                            cleanWs()
                        }
                    }
                }
                stage('Website') {
                    agent { label 'linux-x64 && docker' }
                    steps {
                        sh 'ci/website/build.sh'
                    }
                    post {
                        success {
                            archiveArtifacts artifacts: 'website/*-website.tar.gz', fingerprint: true
                        }
                        cleanup {
                            cleanWs()
                        }
                    }
                }
                stage('Windows x64') {
                    agent { label 'windows-x64' }
                    steps {
                        bat 'powershell -NoProfile -ExecutionPolicy Bypass -File ci\\windows\\build.ps1'
                    }
                    post {
                        success {
                            archiveArtifacts artifacts: 'dist/*-portable.zip, dist/*-setup.exe', fingerprint: true
                        }
                        cleanup {
                            cleanWs()
                        }
                    }
                }
            }
        }
    }

    post {
        success {
            script {
                if (env.AKHSIA_RELEASE_JOB) {
                    build job: env.AKHSIA_RELEASE_JOB, wait: false, parameters: [
                        string(name: 'RELEASE_BRANCH', value: env.BRANCH_NAME),
                        string(name: 'BUILD', value: env.BUILD_NUMBER),
                    ]
                }
            }
        }
    }
}

// The first `version = "..."` line of a TOML file: the package version in Cargo.toml. Outside the
// pipeline's CPS transformation, where a closure passed to a Groovy method like String.find does not run as written.
@NonCPS
String versionIn(String toml) {
    def m = toml =~ /(?m)^version\s*=\s*"([^"]+)"/
    return m.find() ? m.group(1) : null
}
