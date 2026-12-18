// Release builds, for release/* branches.
//
// The branch is named for the version it releases: release/0.2.0. Anything after a dash is a label for a trial
// build, such as release/0.2.0-ci-test, and is not part of the version.
//
// The packages are kept with the build: Akhsia-<version>-linux-amd64.AppImage and the Windows
// Akhsia-<version>-windows-amd64-portable.zip and -setup.exe.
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

                    def branchVersion = env.BRANCH_NAME.replaceFirst('^release/', '').replaceFirst('-.*$', '')
                    def cargoVersion = versionIn(readFile('Cargo.toml'))
                    def packagerVersion = versionIn(readFile('Packager.toml'))
                    echo "Branch ${env.BRANCH_NAME}: Cargo.toml ${cargoVersion}, Packager.toml ${packagerVersion}"
                    if (branchVersion != cargoVersion || branchVersion != packagerVersion) {
                        error("The branch is for ${branchVersion}, but Cargo.toml says ${cargoVersion} and Packager.toml says ${packagerVersion}.")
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

// The first `version = "..."` line of a TOML file: the package version in Cargo.toml and Packager.toml. Outside the
// pipeline's CPS transformation, where a closure passed to a Groovy method like String.find does not run as written.
@NonCPS
String versionIn(String toml) {
    def m = toml =~ /(?m)^version\s*=\s*"([^"]+)"/
    return m.find() ? m.group(1) : null
}
