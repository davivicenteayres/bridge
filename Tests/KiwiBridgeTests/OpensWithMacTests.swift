import AppKit
import BridgeCore
import Testing

@testable import KiwiBridge

@MainActor
struct OpensWithMacTests {
    private final class Item: LoginItem {
        var state = LoginItemState.off
        var becomes = LoginItemState.on
        var refuses = false
        private(set) var calls: [String] = []

        func register() throws { try change("register", becomes) }

        func unregister() throws { try change("unregister", .off) }

        private func change(_ name: String, _ next: LoginItemState) throws {
            calls.append(name)
            if refuses { throw CancellationError() }
            state = next
        }
    }

    @Test("o que se mostra é o que o sistema diz, e só a pessoa o muda")
    func theSystemHasTheLastWord() {
        let item = Item()
        let opens = OpensWithMac(item)
        opens.read()
        #expect(!opens.isOn && item.calls.isEmpty)
        opens.set(true)
        #expect(opens.state == .on && !opens.hasFailed)
        item.state = .off
        opens.read()
        #expect(!opens.isOn && item.calls == ["register"])
        opens.set(true)
        opens.set(false)
        #expect(!opens.isOn && !opens.hasFailed && item.calls == ["register", "register", "unregister"])
    }

    @Test("à espera do sim nos Ajustes do Sistema, di-lo; recusado, não finge")
    func waitingAndRefused() {
        let item = Item()
        item.becomes = .waitsForThePerson
        let opens = OpensWithMac(item)
        opens.set(true)
        #expect(opens.isOn && opens.state == .waitsForThePerson && !opens.hasFailed)
        opens.set(false)
        item.refuses = true
        opens.set(true)
        #expect(!opens.isOn && opens.hasFailed)
        item.refuses = false
        opens.set(true)
        #expect(!opens.hasFailed)
    }

    @Test("ao apagar os dados, deixa de abrir com o Mac; recusado, diz onde se tira")
    func erasingTurnsItOff() {
        let item = Item()
        let opens = OpensWithMac(item)
        #expect(opens.turnOff().isEmpty && item.calls.isEmpty)
        item.state = .waitsForThePerson
        #expect(opens.turnOff().isEmpty && item.state == .off)
        item.state = .on
        item.refuses = true
        #expect(opens.turnOff() == [Words.EraseTold.stillOpens])
        #expect(item.calls == ["unregister", "unregister"])
        #expect(OpensWithMac(nil).turnOff().isEmpty)
    }

    @Test("na demonstração, o interruptor mexe-se e o sistema fica como está")
    func theDemoNeverRegisters() {
        let opens = OpensWithMac(nil)
        opens.set(true)
        #expect(opens.state == .on)
        opens.read()
        #expect(opens.state == .on)
    }

    @Test("só o arranque do Mac abre a Bridge sem janela")
    func onlyTheLoginOpensWithoutAWindow() {
        let event = NSAppleEventDescriptor(
            eventClass: AEEventClass(kCoreEventClass), eventID: AEEventID(kAEOpenApplication), targetDescriptor: nil,
            returnID: AEReturnID(kAutoGenerateReturnID), transactionID: AETransactionID(kAnyTransactionID))
        #expect(OpenedBy.reading(nil) == .thePerson)
        #expect(OpenedBy.reading(event) == .thePerson)
        event.setParam(NSAppleEventDescriptor(enumCode: OSType(keyAELaunchedAsLogInItem)), forKeyword: AEKeyword(keyAEPropData))
        #expect(OpenedBy.reading(event) == .theMac)
    }

    @Test("desligar, reiniciar ou encerrar a conta é o sistema; um pedido sem motivo não é")
    func whoTurnsItOff() {
        let quit = {
            NSAppleEventDescriptor(
                eventClass: AEEventClass(kCoreEventClass), eventID: AEEventID(kAEQuitApplication), targetDescriptor: nil,
                returnID: AEReturnID(kAutoGenerateReturnID), transactionID: AETransactionID(kAnyTransactionID))
        }
        for why in [kAEShutDown, kAERestart, kAEReallyLogOut] {
            let (attribute, parameter) = (quit(), quit())
            attribute.setAttribute(NSAppleEventDescriptor(enumCode: OSType(why)), forKeyword: AEKeyword(kAEQuitReason))
            parameter.setParam(NSAppleEventDescriptor(enumCode: OSType(why)), forKeyword: AEKeyword(kAEQuitReason))
            #expect(AppLifecycle.isTheSystem(attribute) && AppLifecycle.isTheSystem(parameter))
        }
        #expect(!AppLifecycle.isTheSystem(quit()) && !AppLifecycle.isTheSystem(nil))
    }
}
